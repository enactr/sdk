package enactr

import (
	"context"
	"fmt"
	"log/slog"
	"net/http"
	"os"
	"strings"
	"time"

	"connectrpc.com/connect"

	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
	"github.com/enactr/sdk-go/internal/wire"
)

// Client is the Enactr control-plane API client for the 5 public unary services.
type Client struct {
	Flows     *FlowClient
	Runs      *RunClient
	Metadata  *MetadataClient
	Secrets   *SecretClient
	Variables *VariableClient
	Raw       RawClients

	serverURL   string
	workspace   string
	tokens      *tokenManager
	httpClient  *http.Client
	timeout     time.Duration
	retryPolicy wire.RetryPolicy
	connectOpts []connect.ClientOption
}

// RawClients exposes Layer 0 authenticated unary ConnectRPC clients for the
// 5 public enactr.v1 services.
type RawClients struct {
	Flow     enactrv1connect.FlowServiceClient
	Run      enactrv1connect.RunServiceClient
	Metadata enactrv1connect.MetadataServiceClient
	Secret   enactrv1connect.SecretServiceClient
	Variable enactrv1connect.VariableServiceClient
}

type clientConfig struct {
	serverURL         string
	apiToken          wire.SecretToken
	workspace         string
	httpClient        *http.Client
	timeout           time.Duration
	allowInsecureHTTP bool
	connectOpts       []connect.ClientOption
	retryPolicy       wire.RetryPolicy
}

func (c clientConfig) String() string {
	return fmt.Sprintf("enactr.clientConfig{serverURL=%q, workspace=%q, apiToken=[REDACTED]}", c.serverURL, c.workspace)
}

func (c clientConfig) GoString() string { return c.String() }

func (c clientConfig) LogValue() slog.Value {
	return slog.GroupValue(
		slog.String("server_url", c.serverURL),
		slog.String("workspace", c.workspace),
		slog.String("api_token", "[REDACTED]"),
	)
}

// Option configures Client initialization.
type Option func(*clientConfig)

// WithServerURL sets the Enactr server base URL.
func WithServerURL(u string) Option {
	return func(c *clientConfig) { c.serverURL = u }
}

// WithAPIToken sets the workspace API token (exchanged via POST /auth/token).
func WithAPIToken(token string) Option {
	return func(c *clientConfig) { c.apiToken = wire.NewSecretToken(token) }
}

// WithWorkspace sets the optional fail-closed enactr-workspace header guard.
func WithWorkspace(slug string) Option {
	return func(c *clientConfig) { c.workspace = strings.TrimSpace(slug) }
}

// WithHTTPClient sets the underlying *http.Client.
func WithHTTPClient(hc *http.Client) Option {
	return func(c *clientConfig) { c.httpClient = hc }
}

// WithTimeout sets the default per-unary-RPC timeout (defaults to 30s).
func WithTimeout(d time.Duration) Option {
	return func(c *clientConfig) { c.timeout = d }
}

// WithAllowInsecureHTTP permits plaintext http:// URLs for non-loopback hosts.
func WithAllowInsecureHTTP() Option {
	return func(c *clientConfig) { c.allowInsecureHTTP = true }
}

// WithConnectOptions appends additional ConnectRPC client options.
func WithConnectOptions(opts ...connect.ClientOption) Option {
	return func(c *clientConfig) { c.connectOpts = append(c.connectOpts, opts...) }
}

func withRetryPolicy(p wire.RetryPolicy) Option {
	return func(c *clientConfig) { c.retryPolicy = p }
}

// FromEnv initializes a Client from ENACTR_SERVER_URL, ENACTR_TOKEN, and
// optional ENACTR_WORKSPACE. Fails immediately with CodeConfig if both
// ENACTR_TOKEN and ENACTR_ACTION_TOKEN are set.
func FromEnv(ctx context.Context, opts ...Option) (*Client, error) {
	apiTok := strings.TrimSpace(os.Getenv("ENACTR_TOKEN"))
	actionTok := strings.TrimSpace(os.Getenv("ENACTR_ACTION_TOKEN"))
	if apiTok != "" && actionTok != "" {
		return nil, &Error{
			Code:    CodeConfig,
			Message: "ENACTR_TOKEN and ENACTR_ACTION_TOKEN are mutually exclusive; use actionctx.FromEnv() inside action pods or pass an explicit token to enactr.New()",
		}
	}

	envOpts := []Option{
		WithServerURL(os.Getenv("ENACTR_SERVER_URL")),
		WithAPIToken(apiTok),
	}
	if ws := strings.TrimSpace(os.Getenv("ENACTR_WORKSPACE")); ws != "" {
		envOpts = append(envOpts, WithWorkspace(ws))
	}
	return New(ctx, append(envOpts, opts...)...)
}

// New initializes a Client with explicit options.
func New(_ context.Context, opts ...Option) (*Client, error) {
	cfg := clientConfig{
		timeout:     wire.DefaultTimeout,
		retryPolicy: wire.DefaultRetryPolicy(),
	}
	for _, opt := range opts {
		if opt != nil {
			opt(&cfg)
		}
	}

	serverURL, err := wire.ValidateServerURL(cfg.serverURL, cfg.allowInsecureHTTP)
	if err != nil {
		return nil, &Error{Code: CodeConfig, Message: err.Error(), Err: err}
	}
	if cfg.apiToken.IsEmpty() {
		return nil, &Error{Code: CodeConfig, Message: "API token is required (set ENACTR_TOKEN or pass WithAPIToken)"}
	}

	hc := cfg.httpClient
	if hc == nil {
		hc = &http.Client{}
	}

	tm := newTokenManager(serverURL, cfg.apiToken, hc, cfg.timeout, cfg.retryPolicy)

	c := &Client{
		serverURL:   serverURL,
		workspace:   cfg.workspace,
		tokens:      tm,
		httpClient:  hc,
		timeout:     cfg.timeout,
		retryPolicy: cfg.retryPolicy,
		connectOpts: append([]connect.ClientOption(nil), cfg.connectOpts...),
	}
	c.initServices()
	return c, nil
}

func (c *Client) initServices() {
	interceptors := connect.WithInterceptors(
		authInterceptor(c.tokens, c.workspace, c.timeout),
		wire.RetryInterceptor(c.retryPolicy),
	)
	baseOpts := make([]connect.ClientOption, 0, len(c.connectOpts)+1)
	baseOpts = append(baseOpts, interceptors)
	baseOpts = append(baseOpts, c.connectOpts...)

	httpClient := wire.WrapHTTPClient(c.httpClient)
	raw := RawClients{
		Flow:     enactrv1connect.NewFlowServiceClient(httpClient, c.serverURL, baseOpts...),
		Run:      enactrv1connect.NewRunServiceClient(httpClient, c.serverURL, baseOpts...),
		Metadata: enactrv1connect.NewMetadataServiceClient(httpClient, c.serverURL, baseOpts...),
		Secret:   enactrv1connect.NewSecretServiceClient(httpClient, c.serverURL, baseOpts...),
		Variable: enactrv1connect.NewVariableServiceClient(httpClient, c.serverURL, baseOpts...),
	}
	c.Raw = raw
	c.Flows = &FlowClient{raw: raw.Flow}
	c.Runs = &RunClient{raw: raw.Run}
	c.Metadata = &MetadataClient{raw: raw.Metadata}
	c.Secrets = &SecretClient{raw: raw.Secret}
	c.Variables = &VariableClient{raw: raw.Variable}
}

// WithWorkspace returns an immutable clone of Client scoped to the given
// workspace slug, sharing the underlying HTTP client and token cache without
// mutating the receiver.
func (c *Client) WithWorkspace(slug string) *Client {
	clone := &Client{
		serverURL:   c.serverURL,
		workspace:   strings.TrimSpace(slug),
		tokens:      c.tokens,
		httpClient:  c.httpClient,
		timeout:     c.timeout,
		retryPolicy: c.retryPolicy,
		connectOpts: append([]connect.ClientOption(nil), c.connectOpts...),
	}
	clone.initServices()
	return clone
}

// String returns a redacted representation safe for logging and debugging.
func (c *Client) String() string {
	return fmt.Sprintf("enactr.Client{serverURL=%q, workspace=%q, token=[REDACTED]}", c.serverURL, c.workspace)
}

// GoString returns a redacted representation safe for %#v formatting.
func (c *Client) GoString() string { return c.String() }

// LogValue implements slog.LogValuer without exposing credentials.
func (c *Client) LogValue() slog.Value {
	return slog.GroupValue(
		slog.String("server_url", c.serverURL),
		slog.String("workspace", c.workspace),
		slog.String("token", "[REDACTED]"),
	)
}
