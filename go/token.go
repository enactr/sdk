package enactr

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"math"
	"net/http"
	"sync"
	"time"

	"github.com/enactr/sdk-go/internal/wire"
)

const (
	proactiveRefreshLead          = 120 * time.Second
	maxAuthResponseBytes          = 16 * 1024
	defaultTokenTTLSeconds uint64 = 900
	maxTTLSeconds          uint64 = math.MaxInt64 / uint64(time.Second) / 2
)

func safeTTLDuration(expiresIn uint64) time.Duration {
	if expiresIn == 0 {
		expiresIn = defaultTokenTTLSeconds
	}
	if expiresIn > maxTTLSeconds {
		expiresIn = maxTTLSeconds
	}
	return time.Duration(expiresIn) * time.Second
}

type inflightRefresh struct {
	done chan struct{}
	jwt  wire.SecretToken
	gen  uint64
	err  error
}

// tokenManager exchanges a workspace API token via POST /auth/token for a
// short-lived ES256 JWT, caching it behind an RWMutex with singleflight
// proactive refresh at T - 120s and reactive 401 refresh support.
type tokenManager struct {
	serverURL   string
	apiToken    wire.SecretToken
	httpClient  *http.Client
	timeout     time.Duration
	retryPolicy wire.RetryPolicy
	now         func() time.Time

	mu         sync.RWMutex
	jwt        wire.SecretToken
	generation uint64
	refreshAt  time.Time
	inflight   *inflightRefresh
}

func newTokenManager(serverURL string, apiToken wire.SecretToken, hc *http.Client, timeout time.Duration, retryPolicy wire.RetryPolicy) *tokenManager {
	return &tokenManager{
		serverURL:   serverURL,
		apiToken:    apiToken,
		httpClient:  hc,
		timeout:     timeout,
		retryPolicy: retryPolicy,
		now:         time.Now,
	}
}

// String redacts all sensitive credentials.
func (m *tokenManager) String() string {
	return fmt.Sprintf("tokenManager{server=%q, token=[REDACTED]}", m.serverURL)
}

// GoString redacts all sensitive credentials.
func (m *tokenManager) GoString() string { return m.String() }

// LogValue implements slog.LogValuer with credential redaction.
func (m *tokenManager) LogValue() slog.Value {
	return slog.GroupValue(
		slog.String("server", m.serverURL),
		slog.String("token", "[REDACTED]"),
	)
}

// get returns a valid JWT and its generation, performing a singleflight refresh
// if the cache is empty or within the proactive refresh window.
func (m *tokenManager) get(ctx context.Context) (string, uint64, error) {
	m.mu.RLock()
	if !m.jwt.IsEmpty() && m.now().Before(m.refreshAt) {
		jwt := m.jwt.Raw()
		gen := m.generation
		m.mu.RUnlock()
		return jwt, gen, nil
	}
	staleGen := m.generation
	m.mu.RUnlock()
	return m.refresh(ctx, staleGen, false)
}

// forceRefresh performs a singleflight refresh when a caller observed an
// unexpected Unauthenticated response for failedGen.
func (m *tokenManager) forceRefresh(ctx context.Context, failedGen uint64) (string, uint64, error) {
	return m.refresh(ctx, failedGen, true)
}

func (m *tokenManager) refresh(ctx context.Context, staleGen uint64, force bool) (string, uint64, error) {
	if err := ctx.Err(); err != nil {
		return "", 0, err
	}

	m.mu.Lock()
	if !force && !m.jwt.IsEmpty() && m.now().Before(m.refreshAt) {
		jwt, gen := m.jwt.Raw(), m.generation
		m.mu.Unlock()
		return jwt, gen, nil
	}
	if force && m.generation > staleGen && !m.jwt.IsEmpty() && m.now().Before(m.refreshAt) {
		jwt, gen := m.jwt.Raw(), m.generation
		m.mu.Unlock()
		return jwt, gen, nil
	}
	if m.inflight != nil {
		call := m.inflight
		m.mu.Unlock()
		select {
		case <-call.done:
			if call.err != nil {
				return "", 0, call.err
			}
			return call.jwt.Raw(), call.gen, nil
		case <-ctx.Done():
			return "", 0, ctx.Err()
		}
	}

	call := &inflightRefresh{done: make(chan struct{})}
	m.inflight = call
	m.mu.Unlock()

	exTimeout := m.timeout
	if exTimeout <= 0 {
		exTimeout = wire.DefaultTimeout
	}
	exCtx, cancel := context.WithTimeout(context.WithoutCancel(ctx), exTimeout)
	go func() {
		defer cancel()
		jwtStr, expiresIn, err := m.exchangeWithRetry(exCtx)

		m.mu.Lock()
		if err == nil {
			obtainedAt := m.now()
			ttl := safeTTLDuration(expiresIn)
			offset := ttl - proactiveRefreshLead
			if half := ttl / 2; half > offset {
				offset = half
			}
			m.jwt = wire.NewSecretToken(jwtStr)
			m.generation++
			m.refreshAt = obtainedAt.Add(offset)
			call.jwt = m.jwt
			call.gen = m.generation
		} else {
			call.err = err
		}
		m.inflight = nil
		close(call.done)
		m.mu.Unlock()
	}()

	select {
	case <-call.done:
		if call.err != nil {
			return "", 0, call.err
		}
		return call.jwt.Raw(), call.gen, nil
	case <-ctx.Done():
		return "", 0, ctx.Err()
	}
}

type tokenExchangeReq struct {
	Token string `json:"token"`
}

type tokenExchangeResp struct {
	AccessToken string `json:"access_token"`
	ExpiresIn   uint64 `json:"expires_in"`
}

func (m *tokenManager) exchangeWithRetry(ctx context.Context) (string, uint64, error) {
	maxAttempts := m.retryPolicy.MaxAttempts
	if maxAttempts < 1 {
		maxAttempts = 1
	}
	var lastErr error
	for attempt := 1; attempt <= maxAttempts; attempt++ {
		tok, exp, retryAfter, retryable, err := m.exchangeOnce(ctx)
		if err == nil {
			return tok, exp, nil
		}
		lastErr = err
		if !retryable || attempt == maxAttempts {
			break
		}
		if sleepErr := wire.Sleep(ctx, m.retryPolicy.Backoff(attempt, retryAfter)); sleepErr != nil {
			return "", 0, sleepErr
		}
	}
	return "", 0, lastErr
}

func (m *tokenManager) exchangeOnce(ctx context.Context) (string, uint64, time.Duration, bool, error) {
	payload, err := json.Marshal(tokenExchangeReq{Token: m.apiToken.Raw()})
	if err != nil {
		return "", 0, 0, false, &Error{Code: CodeUnknown, Message: "failed to encode token exchange request"}
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, m.serverURL+"/auth/token", bytes.NewReader(payload))
	if err != nil {
		return "", 0, 0, false, &Error{Code: CodeConfig, Message: "failed to build token exchange request", Err: err}
	}
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("Accept", "application/json")
	req.Header.Set("User-Agent", wire.UserAgent)

	resp, err := m.httpClient.Do(req)
	if err != nil {
		if ctx.Err() != nil {
			return "", 0, 0, false, ctx.Err()
		}
		return "", 0, 0, true, &Error{Code: CodeUnavailable, Message: "token exchange transport error", Err: err}
	}
	defer func() {
		_, _ = io.Copy(io.Discard, io.LimitReader(resp.Body, maxAuthResponseBytes))
		_ = resp.Body.Close()
	}()

	switch {
	case resp.StatusCode == http.StatusOK:
		var out tokenExchangeResp
		if err := json.NewDecoder(io.LimitReader(resp.Body, maxAuthResponseBytes)).Decode(&out); err != nil {
			return "", 0, 0, false, &Error{Code: CodeUnknown, Message: "invalid token exchange response"}
		}
		if out.AccessToken == "" {
			return "", 0, 0, false, &Error{Code: CodeUnknown, Message: "incomplete token exchange response"}
		}
		expiresIn := out.ExpiresIn
		if expiresIn == 0 {
			expiresIn = defaultTokenTTLSeconds
		}
		return out.AccessToken, expiresIn, 0, false, nil

	case resp.StatusCode == http.StatusUnauthorized:
		return "", 0, 0, false, &Error{Code: CodeUnauthenticated, Message: "API token rejected by /auth/token"}

	case resp.StatusCode == http.StatusForbidden:
		return "", 0, 0, false, &Error{Code: CodePermissionDenied, Message: "API token forbidden by /auth/token"}

	case resp.StatusCode == http.StatusBadRequest:
		return "", 0, 0, false, &Error{Code: CodeInvalidArgument, Message: "invalid token exchange request"}

	case wire.IsRetryableHTTPStatus(resp.StatusCode):
		retryAfter := wire.ParseRetryAfter(resp.Header.Get("Retry-After"))
		return "", 0, retryAfter, true, &Error{
			Code:    CodeUnavailable,
			Message: fmt.Sprintf("token exchange temporarily unavailable (HTTP %d)", resp.StatusCode),
		}

	default:
		return "", 0, 0, false, &Error{
			Code:    CodeUnknown,
			Message: fmt.Sprintf("token exchange failed (HTTP %d)", resp.StatusCode),
		}
	}
}
