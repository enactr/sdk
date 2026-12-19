package wire

import (
	"context"
	"errors"
	"io"
	"log/slog"
	"math/rand/v2"
	"net"
	"net/http"
	"net/url"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"time"

	"connectrpc.com/connect"
)

const (
	// UserAgent identifies the Enactr Go SDK on HTTP and ConnectRPC requests.
	UserAgent = "enactr-sdk-go/0.1.0"
	// WorkspaceHeader is the optional fail-closed workspace safety guard header.
	WorkspaceHeader = "enactr-workspace"
	// DefaultTimeout is the default per-unary-RPC timeout.
	DefaultTimeout = 30 * time.Second
	// MaxSecretBytes is the maximum allowed secret/variable payload size (64 KiB).
	MaxSecretBytes = 64 * 1024
	// MaxMetadataValueBytes is the maximum allowed flow metadata value size (32 KiB).
	MaxMetadataValueBytes = 32 * 1024
	// MaxMetadataKeyLen is the maximum allowed flow metadata key length.
	MaxMetadataKeyLen = 255
)

var (
	metadataKeyPattern = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9._-]*$`)
	flowSchemePattern  = regexp.MustCompile(`^[a-z][a-z0-9_-]*$`)
)

// ValidMetadataKey checks the server flow metadata key grammar.
func ValidMetadataKey(key string) bool {
	return len(key) >= 1 && len(key) <= MaxMetadataKeyLen && metadataKeyPattern.MatchString(key)
}

// ValidFlowRef checks the canonical Enactr flow reference format (<scheme>://<path>).
func ValidFlowRef(raw string) bool {
	if raw == "" || strings.TrimSpace(raw) != raw || strings.ContainsAny(raw, " \t\r\n@#?") {
		return false
	}
	scheme, rest, ok := strings.Cut(raw, "://")
	if !ok || !flowSchemePattern.MatchString(scheme) || rest == "" {
		return false
	}
	if strings.HasPrefix(rest, "/") || strings.HasSuffix(rest, "/") {
		return false
	}
	for _, seg := range strings.Split(rest, "/") {
		if seg == "" || seg == "." || seg == ".." {
			return false
		}
	}
	return true
}

// SecretToken wraps a sensitive credential so it can never leak into logs,
// fmt formatting, JSON, or text serialization.
type SecretToken struct {
	raw string
}

// NewSecretToken wraps a raw token string.
func NewSecretToken(raw string) SecretToken { return SecretToken{raw: raw} }

// Raw returns the underlying secret value for wire attachment only.
func (s SecretToken) Raw() string { return s.raw }

// IsEmpty reports whether the token is empty.
func (s SecretToken) IsEmpty() bool { return s.raw == "" }

// String always returns "[REDACTED]".
func (s SecretToken) String() string { return "[REDACTED]" }

// GoString always returns "[REDACTED]".
func (s SecretToken) GoString() string { return "[REDACTED]" }

// LogValue implements slog.LogValuer returning "[REDACTED]".
func (s SecretToken) LogValue() slog.Value { return slog.StringValue("[REDACTED]") }

// MarshalText implements encoding.TextMarshaler returning "[REDACTED]".
func (s SecretToken) MarshalText() ([]byte, error) { return []byte("[REDACTED]"), nil }

// MarshalJSON implements json.Marshaler returning `"[REDACTED]"`.
func (s SecretToken) MarshalJSON() ([]byte, error) { return []byte(`"[REDACTED]"`), nil }

// ValidateServerURL normalizes serverURL and enforces HTTPS for non-loopback hosts
// unless allowInsecureHTTP is true.
func ValidateServerURL(raw string, allowInsecureHTTP bool) (string, error) {
	trimmed := strings.TrimRight(strings.TrimSpace(raw), "/")
	if trimmed == "" {
		return "", errors.New("server URL is required")
	}
	u, err := url.Parse(trimmed)
	if err != nil || u.Scheme == "" || u.Host == "" {
		return "", errors.New("server URL must be a valid absolute http(s) URL")
	}
	if u.User != nil {
		return "", errors.New("server URL must not contain userinfo")
	}
	if u.RawQuery != "" || u.ForceQuery || u.Fragment != "" || strings.Contains(trimmed, "#") {
		return "", errors.New("server URL must not contain query or fragment")
	}
	scheme := strings.ToLower(u.Scheme)
	switch scheme {
	case "https":
		return trimmed, nil
	case "http":
		if allowInsecureHTTP || IsLoopbackHost(u.Hostname()) {
			return trimmed, nil
		}
		return "", errors.New("plaintext http:// is only permitted for loopback hosts unless WithAllowInsecureHTTP() is set")
	default:
		return "", errors.New("server URL scheme must be https or http")
	}
}

// IsLoopbackHost reports whether host is localhost, 127.0.0.1, or ::1.
func IsLoopbackHost(host string) bool {
	h := strings.Trim(strings.ToLower(host), "[]")
	if h == "localhost" {
		return true
	}
	ip := net.ParseIP(h)
	return ip != nil && ip.IsLoopback()
}

// RetryableProcedures lists the exact set of read-only public unary procedures
// permitted to auto-retry on transient failures.
var RetryableProcedures = map[string]bool{
	"/enactr.v1.FlowService/GetFlow":            true,
	"/enactr.v1.FlowService/ListFlows":          true,
	"/enactr.v1.FlowService/GetFlowSource":      true,
	"/enactr.v1.RunService/GetRun":              true,
	"/enactr.v1.RunService/ListRuns":            true,
	"/enactr.v1.RunService/GetDispatchInputs":   true,
	"/enactr.v1.RunService/GetMetaData":         true,
	"/enactr.v1.MetadataService/GetMetadata":    true,
	"/enactr.v1.MetadataService/ListMetadata":   true,
	"/enactr.v1.SecretService/ListSecrets":      true,
	"/enactr.v1.SecretService/ListSecretEvents": true,
	"/enactr.v1.VariableService/GetVariable":    true,
	"/enactr.v1.VariableService/ListVariables":  true,
}

// RetryPolicy configures bounded exponential backoff with full jitter.
type RetryPolicy struct {
	MaxAttempts int
	BaseDelay   time.Duration
	MaxDelay    time.Duration
}

// DefaultRetryPolicy returns the spec-defined retry schedule (3 attempts, 250ms base, 2s cap).
func DefaultRetryPolicy() RetryPolicy {
	return RetryPolicy{
		MaxAttempts: 3,
		BaseDelay:   250 * time.Millisecond,
		MaxDelay:    2 * time.Second,
	}
}

// Backoff computes full-jitter delay for retry attempt (1-indexed: 1 = first retry).
// When retryAfter > 0, it is returned as-is; callers bound waits via Sleep(ctx, d).
func (p RetryPolicy) Backoff(retryNum int, retryAfter time.Duration) time.Duration {
	if retryAfter > 0 {
		return retryAfter
	}
	base := p.BaseDelay
	if base <= 0 {
		return 0
	}
	delay := base
	for i := 1; i < retryNum; i++ {
		delay *= 2
		if p.MaxDelay > 0 && delay > p.MaxDelay {
			delay = p.MaxDelay
			break
		}
	}
	if p.MaxDelay > 0 && delay > p.MaxDelay {
		delay = p.MaxDelay
	}
	if delay <= 0 {
		return 0
	}
	return time.Duration(rand.Int64N(int64(delay) + 1))
}

// IsRetryableHTTPStatus reports whether an HTTP status code is transiently retryable.
func IsRetryableHTTPStatus(status int) bool {
	switch status {
	case http.StatusTooManyRequests,
		http.StatusBadGateway,
		http.StatusServiceUnavailable,
		http.StatusGatewayTimeout:
		return true
	default:
		return false
	}
}

// ParseRetryAfter parses an HTTP Retry-After header (seconds or HTTP-date).
func ParseRetryAfter(val string) time.Duration {
	val = strings.TrimSpace(val)
	if val == "" {
		return 0
	}
	if secs, err := strconv.Atoi(val); err == nil && secs > 0 {
		return time.Duration(secs) * time.Second
	}
	if t, err := http.ParseTime(val); err == nil {
		if d := time.Until(t); d > 0 {
			return d
		}
	}
	return 0
}

// IsRetryableConnectError reports whether an error from a unary Connect call is
// transiently retryable and extracts any Retry-After hint.
func IsRetryableConnectError(err error) (bool, time.Duration) {
	if err == nil || errors.Is(err, context.Canceled) || errors.Is(err, context.DeadlineExceeded) {
		return false, 0
	}
	var cErr *connect.Error
	if errors.As(err, &cErr) {
		retryAfter := ParseRetryAfter(cErr.Meta().Get("Retry-After"))
		switch cErr.Code() {
		case connect.CodeUnavailable:
			return true, retryAfter
		case connect.CodeResourceExhausted:
			if retryAfter > 0 {
				return true, retryAfter
			}
			return false, 0
		case connect.CodeUnknown:
			// connect-go wraps underlying net.Error / EOF transport errors as CodeUnknown;
			// fall through to inspect unwrapped transport errors.
		default:
			return false, 0
		}
	}
	var netErr net.Error
	if errors.As(err, &netErr) || errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
		return true, 0
	}
	return false, 0
}

// Sleep waits for d or returns early if ctx is canceled or its deadline expires.
func Sleep(ctx context.Context, d time.Duration) error {
	if err := ctx.Err(); err != nil {
		return err
	}
	if d <= 0 {
		return nil
	}
	if deadline, ok := ctx.Deadline(); ok && time.Until(deadline) <= 0 {
		if err := ctx.Err(); err != nil {
			return err
		}
		return context.DeadlineExceeded
	}
	timer := time.NewTimer(d)
	defer timer.Stop()
	select {
	case <-ctx.Done():
		return ctx.Err()
	case <-timer.C:
		return nil
	}
}

type retryAfterCtxKey struct{}

type retryAfterCapture struct {
	mu    sync.Mutex
	delay time.Duration
}

func (c *retryAfterCapture) set(d time.Duration) {
	if d <= 0 {
		return
	}
	c.mu.Lock()
	c.delay = d
	c.mu.Unlock()
}

func (c *retryAfterCapture) take() time.Duration {
	c.mu.Lock()
	d := c.delay
	c.delay = 0
	c.mu.Unlock()
	return d
}

// WrapHTTPClient wraps hc so HTTP Retry-After headers on retryable proxy responses
// (429/502/503/504) are captured for RetryInterceptor even when non-JSON bodies
// omit Connect error metadata.
func WrapHTTPClient(hc connect.HTTPClient) connect.HTTPClient {
	return &retryAfterHTTPClient{base: hc}
}

type retryAfterHTTPClient struct {
	base connect.HTTPClient
}

func (c *retryAfterHTTPClient) Do(req *http.Request) (*http.Response, error) {
	resp, err := c.base.Do(req)
	if err == nil && resp != nil && IsRetryableHTTPStatus(resp.StatusCode) {
		if cap, ok := req.Context().Value(retryAfterCtxKey{}).(*retryAfterCapture); ok && cap != nil {
			if ra := ParseRetryAfter(resp.Header.Get("Retry-After")); ra > 0 {
				cap.set(ra)
			}
		}
	}
	return resp, err
}

// RetryInterceptor creates a Connect unary interceptor that retries allowlisted
// read-only RPCs on transient failures. Mutations are never retried.
func RetryInterceptor(policy RetryPolicy) connect.UnaryInterceptorFunc {
	if policy.MaxAttempts < 1 {
		policy.MaxAttempts = 1
	}
	return func(next connect.UnaryFunc) connect.UnaryFunc {
		return func(ctx context.Context, req connect.AnyRequest) (connect.AnyResponse, error) {
			if !RetryableProcedures[req.Spec().Procedure] {
				return next(ctx, req)
			}
			cap := &retryAfterCapture{}
			attemptCtx := context.WithValue(ctx, retryAfterCtxKey{}, cap)
			var lastErr error
			for attempt := 1; attempt <= policy.MaxAttempts; attempt++ {
				cap.take()
				resp, err := next(attemptCtx, req)
				if err == nil {
					return resp, nil
				}
				lastErr = err
				if attempt == policy.MaxAttempts {
					break
				}
				capturedRA := cap.take()
				retryable, retryAfter := IsRetryableConnectError(err)
				if retryAfter <= 0 && capturedRA > 0 {
					retryAfter = capturedRA
				}
				if !retryable && capturedRA > 0 {
					var cErr *connect.Error
					if errors.As(err, &cErr) && cErr.Code() == connect.CodeResourceExhausted {
						retryable = true
					}
				}
				if !retryable {
					break
				}
				if sleepErr := Sleep(ctx, policy.Backoff(attempt, retryAfter)); sleepErr != nil {
					return nil, sleepErr
				}
			}
			return nil, lastErr
		}
	}
}
