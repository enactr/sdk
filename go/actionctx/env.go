package actionctx

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"strconv"
	"strings"
	"time"

	"connectrpc.com/connect"

	enactr "github.com/enactr/sdk-go"
	"github.com/enactr/sdk-go/gen/enactr/runtime/v1/runtimev1connect"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
	"github.com/enactr/sdk-go/internal/wire"
)

type config struct {
	httpClient        *http.Client
	timeout           time.Duration
	allowInsecureHTTP bool
	connectOpts       []connect.ClientOption
	retryPolicy       wire.RetryPolicy
}

// Option customizes actionctx.FromEnv.
type Option func(*config)

// WithHTTPClient overrides the underlying *http.Client.
func WithHTTPClient(hc *http.Client) Option {
	return func(c *config) { c.httpClient = hc }
}

// WithTimeout overrides the default 30s unary RPC timeout.
func WithTimeout(d time.Duration) Option {
	return func(c *config) { c.timeout = d }
}

// WithAllowInsecureHTTP permits plaintext http:// URLs for non-loopback hosts.
func WithAllowInsecureHTTP() Option {
	return func(c *config) { c.allowInsecureHTTP = true }
}

// WithConnectOptions appends additional ConnectRPC client options.
func WithConnectOptions(opts ...connect.ClientOption) Option {
	return func(c *config) { c.connectOpts = append(c.connectOpts, opts...) }
}

func withRetryPolicy(p wire.RetryPolicy) Option {
	return func(c *config) { c.retryPolicy = p }
}

// FromEnv reads ENACTR_SERVER_URL, ENACTR_ACTION_TOKEN, and all ENACTR_* runtime
// environment variables. Fails immediately with CodeConfig if ENACTR_TOKEN is
// also set.
func FromEnv(opts ...Option) (*Context, error) {
	apiTok := strings.TrimSpace(os.Getenv("ENACTR_TOKEN"))
	actionTok := strings.TrimSpace(os.Getenv("ENACTR_ACTION_TOKEN"))
	if apiTok != "" && actionTok != "" {
		return nil, &enactr.Error{
			Code:    enactr.CodeConfig,
			Message: "ENACTR_TOKEN and ENACTR_ACTION_TOKEN are mutually exclusive",
		}
	}
	if actionTok == "" {
		return nil, &enactr.Error{
			Code:    enactr.CodeConfig,
			Message: "ENACTR_ACTION_TOKEN is required for actionctx.FromEnv()",
		}
	}

	cfg := config{
		timeout:     wire.DefaultTimeout,
		retryPolicy: wire.DefaultRetryPolicy(),
	}
	for _, opt := range opts {
		if opt != nil {
			opt(&cfg)
		}
	}

	rawURL := os.Getenv("ENACTR_SERVER_URL")
	if strings.TrimSpace(rawURL) == "" {
		rawURL = os.Getenv("ENACTR_URL")
	}
	serverURL, err := wire.ValidateServerURL(rawURL, cfg.allowInsecureHTTP)
	if err != nil {
		return nil, &enactr.Error{Code: enactr.CodeConfig, Message: err.Error(), Err: err}
	}

	inputs, err := parseJSONMapEnv("ENACTR_INPUTS")
	if err != nil {
		return nil, err
	}
	unblockInputs, err := parseJSONMapEnv("ENACTR_UNBLOCK_INPUTS")
	if err != nil {
		return nil, err
	}

	hc := cfg.httpClient
	if hc == nil {
		hc = &http.Client{}
	}

	token := wire.NewSecretToken(actionTok)
	interceptors := connect.WithInterceptors(
		directBearerInterceptor(token, cfg.timeout),
		wire.RetryInterceptor(cfg.retryPolicy),
	)
	baseOpts := make([]connect.ClientOption, 0, len(cfg.connectOpts)+1)
	baseOpts = append(baseOpts, interceptors)
	baseOpts = append(baseOpts, cfg.connectOpts...)

	refName := os.Getenv("ENACTR_REF_NAME")
	if refName == "" {
		refName = os.Getenv("ENACTR_BRANCH")
	}
	sha := os.Getenv("ENACTR_SHA")
	if sha == "" {
		sha = os.Getenv("ENACTR_COMMIT")
	}
	prNum := parseIntEnv("ENACTR_PULL_REQUEST")
	if prNum == 0 {
		prNum = parseIntEnv("ENACTR_PR_NUMBER")
	}

	wrappedHC := wire.WrapHTTPClient(hc)

	return &Context{
		RunID:            os.Getenv("ENACTR_RUN_ID"),
		FlowID:           os.Getenv("ENACTR_FLOW_ID"),
		Flow:             os.Getenv("ENACTR_FLOW"),
		FlowRef:          os.Getenv("ENACTR_FLOW_REF"),
		FlowSHA:          os.Getenv("ENACTR_FLOW_SHA"),
		RunNumber:        int32(parseIntEnv("ENACTR_RUN_NUMBER")),
		RunAttempt:       int32(parseIntEnv("ENACTR_RUN_ATTEMPT")),
		RunMessage:       os.Getenv("ENACTR_RUN_MESSAGE"),
		RunURL:           os.Getenv("ENACTR_RUN_URL"),
		ActionID:         os.Getenv("ENACTR_ACTION_ID"),
		ActionKey:        os.Getenv("ENACTR_ACTION_KEY"),
		Label:            os.Getenv("ENACTR_LABEL"),
		Ref:              os.Getenv("ENACTR_REF"),
		RefName:          refName,
		RefType:          os.Getenv("ENACTR_REF_TYPE"),
		SHA:              sha,
		EventName:        os.Getenv("ENACTR_EVENT_NAME"),
		EventAction:      os.Getenv("ENACTR_EVENT_ACTION"),
		EventPath:        os.Getenv("ENACTR_EVENT_PATH"),
		BaseRef:          os.Getenv("ENACTR_BASE_REF"),
		HeadRef:          os.Getenv("ENACTR_HEAD_REF"),
		HeadSHA:          os.Getenv("ENACTR_HEAD_SHA"),
		PullRequest:      prNum,
		Repository:       os.Getenv("ENACTR_REPOSITORY"),
		RepositoryOwner:  os.Getenv("ENACTR_REPOSITORY_OWNER"),
		RepositoryID:     os.Getenv("ENACTR_REPOSITORY_ID"),
		RepositoryURL:    os.Getenv("ENACTR_REPOSITORY_URL"),
		RepositorySSHURL: os.Getenv("ENACTR_REPOSITORY_SSH_URL"),
		Actor:            os.Getenv("ENACTR_ACTOR"),
		TriggeringActor:  os.Getenv("ENACTR_TRIGGERING_ACTOR"),
		ParallelJob:      parseIntEnv("ENACTR_PARALLEL_JOB"),
		ParallelJobCount: parseIntEnv("ENACTR_PARALLEL_JOB_COUNT"),
		AgentID:          os.Getenv("ENACTR_AGENT_ID"),
		AgentName:        os.Getenv("ENACTR_AGENT_NAME"),
		Workspace:        os.Getenv("ENACTR_WORKSPACE"),
		Tag:              os.Getenv("ENACTR_TAG"),
		Trusted:          parseBoolEnv("ENACTR_TRUSTED"),
		CacheDir:         os.Getenv("ENACTR_CACHE_DIR"),
		Inputs:           inputs,
		UnblockInputs:    unblockInputs,
		serverURL:        serverURL,
		actionToken:      token,
		actionCtx:        runtimev1connect.NewActionContextServiceClient(wrappedHC, serverURL, baseOpts...),
		runs:             enactrv1connect.NewRunServiceClient(wrappedHC, serverURL, baseOpts...),
		metadata:         enactrv1connect.NewMetadataServiceClient(wrappedHC, serverURL, baseOpts...),
	}, nil
}

func directBearerInterceptor(token wire.SecretToken, timeout time.Duration) connect.UnaryInterceptorFunc {
	return func(next connect.UnaryFunc) connect.UnaryFunc {
		return func(ctx context.Context, req connect.AnyRequest) (connect.AnyResponse, error) {
			callCtx := ctx
			var cancel context.CancelFunc
			if timeout > 0 {
				callCtx, cancel = context.WithTimeout(ctx, timeout)
				defer cancel()
			}
			req.Header().Set("User-Agent", wire.UserAgent)
			req.Header().Set("Authorization", "Bearer "+token.Raw())
			resp, err := next(callCtx, req)
			if err != nil && callCtx.Err() != nil {
				return nil, callCtx.Err()
			}
			return resp, err
		}
	}
}

func parseIntEnv(key string) int {
	raw := strings.TrimSpace(os.Getenv(key))
	if raw == "" {
		return 0
	}
	v, err := strconv.Atoi(raw)
	if err != nil {
		return 0
	}
	return v
}

func parseBoolEnv(key string) bool {
	switch strings.ToLower(strings.TrimSpace(os.Getenv(key))) {
	case "true", "1", "yes":
		return true
	default:
		return false
	}
}

func parseJSONMapEnv(key string) (map[string]string, error) {
	raw := strings.TrimSpace(os.Getenv(key))
	if raw == "" {
		return nil, nil
	}
	var obj map[string]json.RawMessage
	if err := json.Unmarshal([]byte(raw), &obj); err != nil {
		return nil, &enactr.Error{
			Code:    enactr.CodeConfig,
			Message: fmt.Sprintf("invalid JSON in %s", key),
			Err:     err,
		}
	}
	if obj == nil {
		return nil, &enactr.Error{
			Code:    enactr.CodeConfig,
			Message: fmt.Sprintf("%s must be a JSON object", key),
		}
	}
	out := make(map[string]string, len(obj))
	for k, v := range obj {
		trimmed := bytes.TrimSpace(v)
		if bytes.Equal(trimmed, []byte("null")) {
			out[k] = ""
			continue
		}
		var s string
		if err := json.Unmarshal(trimmed, &s); err == nil {
			out[k] = s
			continue
		}
		var compact bytes.Buffer
		if err := json.Compact(&compact, trimmed); err == nil {
			out[k] = compact.String()
		} else {
			out[k] = string(trimmed)
		}
	}
	return out, nil
}
