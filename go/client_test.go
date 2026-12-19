package enactr

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"strings"
	"testing"
	"time"

	"connectrpc.com/connect"
	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/types/known/durationpb"
	"google.golang.org/protobuf/types/known/timestamppb"

	"github.com/enactr/sdk-go/flow"
	runtimev1 "github.com/enactr/sdk-go/gen/enactr/runtime/v1"
	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/internal/wire"
)

func TestClientURLAndTLSValidation(t *testing.T) {
	ctx := context.Background()
	tok := WithAPIToken("en_api_test_token_value")

	t.Run("allowed URLs and trailing slash normalization", func(t *testing.T) {
		cases := []struct {
			name string
			raw  string
			want string
			opts []Option
		}{
			{"https standard", "https://api.enactr.io", "https://api.enactr.io", nil},
			{"https trailing slashes", "https://api.enactr.io///", "https://api.enactr.io", nil},
			{"https padded whitespace", "  https://api.enactr.io/  ", "https://api.enactr.io", nil},
			{"loopback ipv4", "http://127.0.0.1:8080", "http://127.0.0.1:8080", nil},
			{"loopback localhost", "http://localhost:8080/", "http://localhost:8080", nil},
			{"loopback LOCALHOST", "http://LOCALHOST:9090", "http://LOCALHOST:9090", nil},
			{"loopback ipv6", "http://[::1]:8080/", "http://[::1]:8080", nil},
			{"non-loopback http with opt-in", "http://api.enactr.io/", "http://api.enactr.io", []Option{WithAllowInsecureHTTP()}},
		}
		for _, tc := range cases {
			t.Run(tc.name, func(t *testing.T) {
				opts := append([]Option{WithServerURL(tc.raw), tok}, tc.opts...)
				c, err := New(ctx, opts...)
				if err != nil {
					t.Fatalf("New(%q) unexpected error: %v", tc.raw, err)
				}
				if c.serverURL != tc.want {
					t.Fatalf("serverURL = %q, want %q", c.serverURL, tc.want)
				}
				if c.Flows == nil || c.Runs == nil || c.Metadata == nil || c.Secrets == nil || c.Variables == nil {
					t.Fatal("expected all 5 service clients initialized")
				}
				if c.Raw.Flow == nil || c.Raw.Run == nil || c.Raw.Metadata == nil || c.Raw.Secret == nil || c.Raw.Variable == nil {
					t.Fatal("expected all 5 raw ConnectRPC clients initialized")
				}
			})
		}
	})

	t.Run("rejected URLs fail with CodeConfig", func(t *testing.T) {
		badURLs := []struct {
			name string
			raw  string
		}{
			{"non-loopback http", "http://api.enactr.io"},
			{"non-loopback http port", "http://10.0.0.5:8080"},
			{"ftp scheme", "ftp://example.com"},
			{"ws scheme", "ws://localhost:8080"},
			{"empty URL", ""},
			{"whitespace URL", "   "},
			{"malformed scheme", "://bad"},
			{"missing host", "https://"},
			{"schemeless host", "api.enactr.io"},
			{"userinfo", "https://user:pass@api.enactr.io"},
			{"query", "https://api.enactr.io?foo=bar"},
			{"empty query", "https://api.enactr.io?"},
			{"fragment", "https://api.enactr.io#sec"},
			{"empty fragment", "https://api.enactr.io#"},
		}
		for _, tc := range badURLs {
			t.Run(tc.name, func(t *testing.T) {
				_, err := New(ctx, WithServerURL(tc.raw), tok)
				if !IsConfig(err) {
					t.Fatalf("New(%q) expected CodeConfig error, got %v", tc.raw, err)
				}
			})
		}
	})
}

func TestClientAuthConfigAndOptions(t *testing.T) {
	ctx := context.Background()

	t.Run("empty or missing token rejected", func(t *testing.T) {
		if _, err := New(ctx, WithServerURL("https://api.enactr.io")); !IsConfig(err) {
			t.Fatalf("missing token expected CodeConfig, got %v", err)
		}
		if _, err := New(ctx, WithServerURL("https://api.enactr.io"), WithAPIToken("")); !IsConfig(err) {
			t.Fatalf("empty token expected CodeConfig, got %v", err)
		}
	})

	t.Run("FromEnv dual token mutual exclusion", func(t *testing.T) {
		t.Setenv("ENACTR_SERVER_URL", "https://api.enactr.io")
		t.Setenv("ENACTR_TOKEN", "en_api_secret")
		t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.action.jwt")
		_, err := FromEnv(ctx)
		if !IsConfig(err) {
			t.Fatalf("expected CodeConfig on dual tokens, got %v", err)
		}
	})

	t.Run("FromEnv reads server URL, token, workspace and allows option overrides", func(t *testing.T) {
		t.Setenv("ENACTR_SERVER_URL", "https://env.enactr.io/")
		t.Setenv("ENACTR_TOKEN", "en_api_from_env")
		t.Setenv("ENACTR_ACTION_TOKEN", "")
		t.Setenv("ENACTR_WORKSPACE", "  acme-prod  ")

		c, err := FromEnv(ctx)
		if err != nil {
			t.Fatalf("FromEnv unexpected error: %v", err)
		}
		if c.serverURL != "https://env.enactr.io" {
			t.Fatalf("serverURL = %q, want https://env.enactr.io", c.serverURL)
		}
		if c.workspace != "acme-prod" {
			t.Fatalf("workspace = %q, want acme-prod", c.workspace)
		}

		cOverride, err := FromEnv(ctx, WithWorkspace("staging"), WithTimeout(45*time.Second))
		if err != nil {
			t.Fatalf("FromEnv with overrides unexpected error: %v", err)
		}
		if cOverride.workspace != "staging" {
			t.Fatalf("overridden workspace = %q, want staging", cOverride.workspace)
		}
		if cOverride.timeout != 45*time.Second {
			t.Fatalf("overridden timeout = %v, want 45s", cOverride.timeout)
		}
	})

	t.Run("WithWorkspace immutability and shared token cache", func(t *testing.T) {
		customHC := &http.Client{Timeout: 12 * time.Second}
		customRetry := wire.RetryPolicy{MaxAttempts: 5, BaseDelay: 100 * time.Millisecond, MaxDelay: 1 * time.Second}
		parent, err := New(ctx,
			nil,
			WithServerURL("https://api.enactr.io"),
			WithAPIToken("en_api_parent_token"),
			WithWorkspace("ws-alpha"),
			WithHTTPClient(customHC),
			WithTimeout(15*time.Second),
			WithConnectOptions(connect.WithGRPC()),
			withRetryPolicy(customRetry),
		)
		if err != nil {
			t.Fatalf("New unexpected error: %v", err)
		}
		child := parent.WithWorkspace("  ws-beta  ")

		if parent.workspace != "ws-alpha" {
			t.Fatalf("parent workspace mutated: %q", parent.workspace)
		}
		if child.workspace != "ws-beta" {
			t.Fatalf("child workspace = %q, want ws-beta", child.workspace)
		}
		if parent.tokens != child.tokens {
			t.Fatal("expected child to share parent tokenManager")
		}
		if parent.httpClient != customHC || child.httpClient != customHC {
			t.Fatal("expected custom http.Client to be preserved across clone")
		}
		if child.timeout != 15*time.Second || child.retryPolicy != customRetry {
			t.Fatal("expected timeout and retry policy preserved across clone")
		}
		if parent.Flows == child.Flows || parent.Runs == child.Runs {
			t.Fatal("expected cloned client to own distinct service wrappers")
		}
	})

	t.Run("GlobalScope returns non-nil empty string pointer", func(t *testing.T) {
		s := GlobalScope()
		if s == nil || *s != "" {
			t.Fatalf("GlobalScope() = %v, want non-nil pointer to empty string", s)
		}
	})
}

func TestCredentialRedaction(t *testing.T) {
	const rawAPI = "en_api_ULTRA_SECRET_DO_NOT_LEAK_9911"
	const rawAction = "eyJhbGciOiJFUzI1NiJ9.ACTION_SECRET_PAYLOAD.sig"
	const rawSecretVal = "SUPER_SECRET_DB_PASSWORD_XYZ"

	c, err := New(context.Background(),
		WithServerURL("https://api.enactr.io"),
		WithAPIToken(rawAPI),
		WithWorkspace("acme"),
	)
	if err != nil {
		t.Fatalf("New unexpected error: %v", err)
	}

	tok := wire.NewSecretToken(rawAction)
	cfg := clientConfig{serverURL: "https://api.enactr.io", apiToken: wire.NewSecretToken(rawAPI), workspace: "acme"}
	secBytes := SecretBytes(rawSecretVal)
	sdkErr := &Error{Code: CodeInvalidArgument, Message: "secret value exceeds 64 KiB limit"}

	checkNoLeak := func(label, rendered string) {
		t.Helper()
		for _, secret := range []string{rawAPI, rawAction, rawSecretVal} {
			if strings.Contains(rendered, secret) {
				t.Fatalf("%s leaked credential %q in output: %s", label, secret, rendered)
			}
		}
	}

	// *Client
	checkNoLeak("Client Sprint", fmt.Sprint(c))
	checkNoLeak("Client %v", fmt.Sprintf("%v", c))
	checkNoLeak("Client %+v", fmt.Sprintf("%+v", c))
	checkNoLeak("Client %#v", fmt.Sprintf("%#v", c))
	checkNoLeak("Client LogValue", fmt.Sprint(c.LogValue()))
	if !strings.Contains(c.String(), "[REDACTED]") {
		t.Fatalf("expected [REDACTED] in Client.String(), got %q", c.String())
	}

	// *tokenManager
	checkNoLeak("tokenManager Sprint", fmt.Sprint(c.tokens))
	checkNoLeak("tokenManager %+v", fmt.Sprintf("%+v", c.tokens))
	checkNoLeak("tokenManager %#v", fmt.Sprintf("%#v", c.tokens))
	checkNoLeak("tokenManager LogValue", fmt.Sprint(c.tokens.LogValue()))

	// clientConfig
	checkNoLeak("clientConfig %v", fmt.Sprintf("%v", cfg))
	checkNoLeak("clientConfig %+v", fmt.Sprintf("%+v", cfg))
	checkNoLeak("clientConfig %#v", fmt.Sprintf("%#v", cfg))

	// wire.SecretToken
	checkNoLeak("SecretToken Sprint", fmt.Sprint(tok))
	checkNoLeak("SecretToken %+v", fmt.Sprintf("%+v", tok))
	checkNoLeak("SecretToken %#v", fmt.Sprintf("%#v", tok))
	checkNoLeak("SecretToken LogValue", fmt.Sprint(tok.LogValue()))
	textBytes, err := tok.MarshalText()
	if err != nil || string(textBytes) != "[REDACTED]" {
		t.Fatalf("SecretToken.MarshalText() = %q, %v; want [REDACTED]", string(textBytes), err)
	}
	if tok.Raw() != rawAction {
		t.Fatal("SecretToken.Raw() should return underlying token for wire attachment")
	}

	// SecretBytes
	checkNoLeak("SecretBytes Sprint", fmt.Sprint(secBytes))
	checkNoLeak("SecretBytes %+v", fmt.Sprintf("%+v", secBytes))
	checkNoLeak("SecretBytes %#v", fmt.Sprintf("%#v", secBytes))
	if secBytes.LogValue().Kind() != slog.KindString || secBytes.LogValue().String() != "[REDACTED]" {
		t.Fatalf("SecretBytes.LogValue() = %v, want [REDACTED]", secBytes.LogValue())
	}
	if secText, err := secBytes.MarshalText(); err != nil || string(secText) != "[REDACTED]" {
		t.Fatalf("SecretBytes.MarshalText() = %q, %v; want [REDACTED]", string(secText), err)
	}
	secJSON, err := json.Marshal(struct {
		Secret SecretBytes `json:"secret"`
	}{Secret: secBytes})
	if err != nil {
		t.Fatalf("json.Marshal(SecretBytes) failed: %v", err)
	}
	if string(secJSON) != `{"secret":"[REDACTED]"}` {
		t.Fatalf("json.Marshal(SecretBytes) = %s, want {\"secret\":\"[REDACTED]\"}", string(secJSON))
	}
	if strings.Contains(string(secJSON), base64.StdEncoding.EncodeToString([]byte(rawSecretVal))) {
		t.Fatalf("json.Marshal(SecretBytes) leaked base64 secret: %s", string(secJSON))
	}
	tokJSON, err := json.Marshal(tok)
	if err != nil || string(tokJSON) != `"[REDACTED]"` {
		t.Fatalf("json.Marshal(SecretToken) = %s, %v; want \"[REDACTED]\"", string(tokJSON), err)
	}

	// *Error
	checkNoLeak("Error Sprint", fmt.Sprint(sdkErr))
	checkNoLeak("Error %+v", fmt.Sprintf("%+v", sdkErr))
	checkNoLeak("Error %#v", fmt.Sprintf("%#v", sdkErr))
}

func TestClientSidePayloadBoundsNoNetwork(t *testing.T) {
	ctx := context.Background()
	c, err := New(ctx, WithServerURL("https://api.enactr.io"), WithAPIToken("en_api_local_validation_only"))
	if err != nil {
		t.Fatalf("New unexpected error: %v", err)
	}

	assertInvalid := func(label string, err error) {
		t.Helper()
		if !IsInvalidArgument(err) {
			t.Fatalf("%s: expected IsInvalidArgument, got %T (%v)", label, err, err)
		}
	}

	// Secrets: empty name, empty value, >64 KiB, invalid UTF-8
	_, err = c.Secrets.Put(ctx, "", []byte("val"))
	assertInvalid("secret empty name", err)
	_, err = c.Secrets.Put(ctx, "API_KEY", nil)
	assertInvalid("secret nil value", err)
	_, err = c.Secrets.Put(ctx, "API_KEY", []byte{})
	assertInvalid("secret empty value", err)

	oversizedSecret := []byte(strings.Repeat("S", wire.MaxSecretBytes+1))
	_, err = c.Secrets.Put(ctx, "API_KEY", oversizedSecret)
	assertInvalid("secret >64 KiB", err)
	if strings.Contains(err.Error(), "SSSS") {
		t.Fatal("oversized secret error message leaked payload")
	}
	_, err = c.Secrets.Put(ctx, "API_KEY", []byte{0xff, 0xfe, 0xfd})
	assertInvalid("secret invalid UTF-8", err)

	// Variables: empty name, >64 KiB, invalid UTF-8
	_, err = c.Variables.Put(ctx, "", "val")
	assertInvalid("variable empty name", err)
	_, err = c.Variables.Put(ctx, "VAR_BIG", strings.Repeat("v", wire.MaxSecretBytes+1))
	assertInvalid("variable >64 KiB", err)
	_, err = c.Variables.Put(ctx, "VAR_BAD_UTF8", string([]byte{0xff, 0xfe}))
	assertInvalid("variable invalid UTF-8", err)

	// Flow metadata keys & values
	badMetaKeys := []string{
		"",
		".leading.dot",
		"-leading-dash",
		"_leading_underscore",
		"has space",
		"tab\tkey",
		"slash/key",
		"colon:key",
		strings.Repeat("k", wire.MaxMetadataKeyLen+1),
	}
	for _, k := range badMetaKeys {
		_, err = c.Metadata.Get(ctx, "enactr://svc/app", k, nil)
		assertInvalid("Metadata.Get bad key "+k, err)
		err = c.Metadata.Delete(ctx, "enactr://svc/app", k, nil)
		assertInvalid("Metadata.Delete bad key "+k, err)
		err = c.Runs.SetMetaData(ctx, "run-1", k, "ok")
		assertInvalid("Runs.SetMetaData bad key "+k, err)
	}
	err = c.Runs.SetMetaData(ctx, "", "valid.key", "ok")
	assertInvalid("Runs.SetMetaData empty runID", err)
	err = c.Runs.SetMetaData(ctx, "run-1", "valid.key", strings.Repeat("x", wire.MaxMetadataValueBytes+1))
	assertInvalid("Runs.SetMetaData >32 KiB value", err)
	err = c.Runs.SetMetaData(ctx, "run-1", "valid.key", string([]byte{0xff, 0xfe}))
	assertInvalid("Runs.SetMetaData invalid UTF-8", err)

	// Invalid flow refs across Flows, Runs, Metadata
	badFlowRefs := []string{
		"",
		"   ",
		"no-scheme/flow",
		"enactr://",
		"enactr:///leading-slash",
		"enactr://trailing-slash/",
		"enactr://a//b",
		"enactr://a/../b",
		"enactr://has space",
		"enactr://user@host",
		"enactr://flow?q=1",
		"enactr://flow#frag",
		"123://owner/repo/ci.yaml",
		"UPPER://owner/repo/ci.yaml",
	}
	for _, ref := range badFlowRefs {
		_, err = c.Flows.Get(ctx, ref)
		assertInvalid("Flows.Get "+ref, err)
		_, err = c.Flows.Put(ctx, ref, "actions: []")
		assertInvalid("Flows.Put "+ref, err)
		_, err = c.Flows.GetSource(ctx, ref)
		assertInvalid("Flows.GetSource "+ref, err)
		err = c.Flows.Delete(ctx, ref)
		assertInvalid("Flows.Delete "+ref, err)
		_, err = c.Flows.Disable(ctx, ref, "maintenance")
		assertInvalid("Flows.Disable "+ref, err)
		_, err = c.Flows.Enable(ctx, ref)
		assertInvalid("Flows.Enable "+ref, err)
		_, err = c.Runs.Create(ctx, CreateRunInput{FlowRef: ref})
		assertInvalid("Runs.Create "+ref, err)
		_, err = c.Runs.GetDispatchInputs(ctx, ref, "main")
		assertInvalid("Runs.GetDispatchInputs "+ref, err)
		_, err = c.Runs.Get(ctx, ref, 1)
		assertInvalid("Runs.Get "+ref, err)
		_, err = c.Runs.Wait(ctx, ref, 1, WaitOptions{})
		assertInvalid("Runs.Wait "+ref, err)
		_, err = c.Runs.Cancel(ctx, ref, 1)
		assertInvalid("Runs.Cancel "+ref, err)
		_, err = c.Runs.Retry(ctx, ref, 1, false)
		assertInvalid("Runs.Retry "+ref, err)
		_, err = c.Metadata.List(ctx, ref, nil)
		assertInvalid("Metadata.List "+ref, err)
	}

	// PutFlow nil and offline flow validation before network
	_, err = c.Flows.PutFlow(ctx, "enactr://ops/release", nil)
	assertInvalid("Flows.PutFlow nil flow", err)
	_, err = c.Flows.PutFlow(ctx, "enactr://ops/release", flow.New("empty").Build())
	var ve *flow.ValidationError
	if !errors.As(err, &ve) {
		t.Fatalf("Flows.PutFlow invalid flow expected *flow.ValidationError, got %T (%v)", err, err)
	}

	// Invalid run numbers (<= 0)
	for _, n := range []int32{0, -1, -999} {
		_, err = c.Runs.Get(ctx, "enactr://ops/release", n)
		assertInvalid(fmt.Sprintf("Runs.Get runNumber=%d", n), err)
		_, err = c.Runs.Wait(ctx, "enactr://ops/release", n, WaitOptions{})
		assertInvalid(fmt.Sprintf("Runs.Wait runNumber=%d", n), err)
		_, err = c.Runs.Cancel(ctx, "enactr://ops/release", n)
		assertInvalid(fmt.Sprintf("Runs.Cancel runNumber=%d", n), err)
		_, err = c.Runs.Retry(ctx, "enactr://ops/release", n, true)
		assertInvalid(fmt.Sprintf("Runs.Retry runNumber=%d", n), err)
	}
}

func TestErrorTaxonomyAndPredicates(t *testing.T) {
	type predEntry struct {
		name string
		code Code
		fn   func(error) bool
	}
	preds := []predEntry{
		{"IsNotFound", CodeNotFound, IsNotFound},
		{"IsPermissionDenied", CodePermissionDenied, IsPermissionDenied},
		{"IsUnauthenticated", CodeUnauthenticated, IsUnauthenticated},
		{"IsFailedPrecondition", CodeFailedPrecondition, IsFailedPrecondition},
		{"IsInvalidArgument", CodeInvalidArgument, IsInvalidArgument},
		{"IsResourceExhausted", CodeResourceExhausted, IsResourceExhausted},
		{"IsUnavailable", CodeUnavailable, IsUnavailable},
		{"IsConfig", CodeConfig, IsConfig},
	}

	sentinel := errors.New("underlying cause")
	for _, p := range preds {
		e := &Error{Code: p.code, Message: "detail", Err: sentinel}
		wrapped := fmt.Errorf("outer: %w", e)

		// Verify matching predicate returns true and all others return false.
		for _, other := range preds {
			want := other.code == p.code
			if got := other.fn(e); got != want {
				t.Fatalf("%s(%s) = %v, want %v", other.name, p.code, got, want)
			}
			if got := other.fn(wrapped); got != want {
				t.Fatalf("%s(wrapped %s) = %v, want %v", other.name, p.code, got, want)
			}
			if other.fn(nil) {
				t.Fatalf("%s(nil) = true, want false", other.name)
			}
		}

		// Verify errors.As and errors.Is unwrapping.
		var target *Error
		if !errors.As(wrapped, &target) || target.Code != p.code {
			t.Fatalf("errors.As failed for %s", p.code)
		}
		if !errors.Is(wrapped, sentinel) {
			t.Fatalf("errors.Is did not unwrap sentinel for %s", p.code)
		}
	}

	// Error.Error() formatting variants.
	if got := (&Error{Code: CodeNotFound, Message: "missing"}).Error(); got != "enactr: not_found: missing" {
		t.Fatalf("Error() with message = %q", got)
	}
	if got := (&Error{Code: CodeUnavailable, Err: sentinel}).Error(); got != "enactr: unavailable: underlying cause" {
		t.Fatalf("Error() with Err = %q", got)
	}
	if got := (&Error{Code: CodeUnknown}).Error(); got != "enactr: unknown" {
		t.Fatalf("Error() code-only = %q", got)
	}

	// MapConnectError coverage.
	if MapConnectError(nil) != nil {
		t.Fatal("MapConnectError(nil) != nil")
	}
	existing := &Error{Code: CodeConfig, Message: "already mapped"}
	if MapConnectError(existing) != existing {
		t.Fatal("MapConnectError should preserve existing *Error")
	}
	if !errors.Is(MapConnectError(context.Canceled), context.Canceled) {
		t.Fatal("MapConnectError should preserve context.Canceled")
	}
	if !errors.Is(MapConnectError(context.DeadlineExceeded), context.DeadlineExceeded) {
		t.Fatal("MapConnectError should preserve context.DeadlineExceeded")
	}

	connectCases := []struct {
		cc   connect.Code
		want Code
	}{
		{connect.CodeUnauthenticated, CodeUnauthenticated},
		{connect.CodePermissionDenied, CodePermissionDenied},
		{connect.CodeNotFound, CodeNotFound},
		{connect.CodeFailedPrecondition, CodeFailedPrecondition},
		{connect.CodeInvalidArgument, CodeInvalidArgument},
		{connect.CodeResourceExhausted, CodeResourceExhausted},
		{connect.CodeUnavailable, CodeUnavailable},
		{connect.CodeDeadlineExceeded, CodeUnavailable},
		{connect.CodeInternal, CodeUnknown},
	}
	for _, tc := range connectCases {
		mapped := MapConnectError(connect.NewError(tc.cc, errors.New("boom")))
		var target *Error
		if !errors.As(mapped, &target) || target.Code != tc.want {
			t.Fatalf("MapConnectError(%v) = %v, want code %s", tc.cc, mapped, tc.want)
		}
		if tc.cc == connect.CodeDeadlineExceeded && !errors.Is(mapped, context.DeadlineExceeded) {
			t.Fatalf("MapConnectError(CodeDeadlineExceeded) = %v, want errors.Is(_, context.DeadlineExceeded)", mapped)
		}
	}
	plainMapped := MapConnectError(sentinel)
	var plainTarget *Error
	if !errors.As(plainMapped, &plainTarget) || plainTarget.Code != CodeUnknown || !errors.Is(plainMapped, sentinel) {
		t.Fatalf("MapConnectError(sentinel) = %v, want CodeUnknown wrapping sentinel", plainMapped)
	}
}

func TestWireRetryHelpersAndPollDelay(t *testing.T) {
	// Exactly 13 read-only procedures are retryable; mutations are never retryable.
	if len(wire.RetryableProcedures) != 13 {
		t.Fatalf("expected 13 retryable read-only procedures, got %d", len(wire.RetryableProcedures))
	}
	nonRetryable := []string{
		"/enactr.v1.FlowService/PutFlow",
		"/enactr.v1.FlowService/DeleteFlow",
		"/enactr.v1.RunService/CreateRun",
		"/enactr.v1.RunService/CancelRun",
		"/enactr.v1.RunService/RetryRun",
		"/enactr.v1.RunService/ApproveRun",
		"/enactr.v1.RunService/UnblockAction",
		"/enactr.v1.SecretService/PutSecret",
		"/enactr.v1.VariableService/PutVariable",
		"/enactr.runtime.v1.ActionContextService/UploadActions",
	}
	for _, proc := range nonRetryable {
		if wire.RetryableProcedures[proc] {
			t.Fatalf("mutation procedure %q must not be retryable", proc)
		}
	}

	p := wire.DefaultRetryPolicy()
	if p.MaxAttempts != 3 || p.BaseDelay != 250*time.Millisecond || p.MaxDelay != 2*time.Second {
		t.Fatalf("unexpected default retry policy: %+v", p)
	}
	if d := p.Backoff(1, 500*time.Millisecond); d != 500*time.Millisecond {
		t.Fatalf("Backoff with Retry-After = %v, want 500ms", d)
	}
	if d := p.Backoff(1, 10*time.Second); d != 10*time.Second {
		t.Fatalf("Backoff should preserve Retry-After without capping at MaxDelay: got %v, want 10s", d)
	}
	for attempt := 1; attempt <= 5; attempt++ {
		if d := p.Backoff(attempt, 0); d < 0 || d > p.MaxDelay {
			t.Fatalf("Backoff(%d) = %v out of [0, %v]", attempt, d, p.MaxDelay)
		}
	}

	if wire.ParseRetryAfter("5") != 5*time.Second {
		t.Fatalf("ParseRetryAfter(\"5\") = %v", wire.ParseRetryAfter("5"))
	}
	if wire.ParseRetryAfter("") != 0 || wire.ParseRetryAfter("-1") != 0 || wire.ParseRetryAfter("invalid") != 0 {
		t.Fatal("ParseRetryAfter should return 0 for invalid values")
	}

	for _, status := range []int{429, 502, 503, 504} {
		if !wire.IsRetryableHTTPStatus(status) {
			t.Fatalf("HTTP %d should be retryable", status)
		}
	}
	for _, status := range []int{200, 400, 401, 403, 404, 500} {
		if wire.IsRetryableHTTPStatus(status) {
			t.Fatalf("HTTP %d should not be retryable", status)
		}
	}

	unavail := connect.NewError(connect.CodeUnavailable, errors.New("try again"))
	unavail.Meta().Set("Retry-After", "2")
	if ok, ra := wire.IsRetryableConnectError(unavail); !ok || ra != 2*time.Second {
		t.Fatalf("IsRetryableConnectError(Unavailable) = (%v, %v), want (true, 2s)", ok, ra)
	}
	rateLimited := connect.NewError(connect.CodeResourceExhausted, errors.New("slow down"))
	rateLimited.Meta().Set("Retry-After", "3")
	if ok, ra := wire.IsRetryableConnectError(rateLimited); !ok || ra != 3*time.Second {
		t.Fatalf("IsRetryableConnectError(ResourceExhausted+Retry-After) = (%v, %v), want (true, 3s)", ok, ra)
	}
	if ok, _ := wire.IsRetryableConnectError(connect.NewError(connect.CodeResourceExhausted, errors.New("quota"))); ok {
		t.Fatal("ResourceExhausted without Retry-After should not be retryable")
	}
	if ok, _ := wire.IsRetryableConnectError(connect.NewError(connect.CodeUnknown, io.ErrUnexpectedEOF)); !ok {
		t.Fatal("CodeUnknown wrapping io.ErrUnexpectedEOF should be retryable")
	}
	if ok, _ := wire.IsRetryableConnectError(connect.NewError(connect.CodeUnknown, errors.New("opaque"))); ok {
		t.Fatal("CodeUnknown wrapping non-network error should not be retryable")
	}
	if ok, _ := wire.IsRetryableConnectError(connect.NewError(connect.CodeInvalidArgument, errors.New("bad"))); ok {
		t.Fatal("InvalidArgument should not be retryable")
	}
	if ok, _ := wire.IsRetryableConnectError(io.ErrUnexpectedEOF); !ok {
		t.Fatal("ErrUnexpectedEOF should be retryable")
	}
	if ok, _ := wire.IsRetryableConnectError(context.Canceled); ok {
		t.Fatal("context.Canceled should not be retryable")
	}

	canceledCtx, cancel := context.WithCancel(context.Background())
	cancel()
	if err := wire.Sleep(canceledCtx, time.Second); !errors.Is(err, context.Canceled) {
		t.Fatalf("Sleep(canceledCtx) = %v, want context.Canceled", err)
	}
	shortCtx, shortCancel := context.WithTimeout(context.Background(), 20*time.Millisecond)
	defer shortCancel()
	if err := wire.Sleep(shortCtx, 5*time.Second); !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("Sleep(shortCtx, 5s) = %v, want context.DeadlineExceeded", err)
	}

	// Adaptive poll delay windows & max cap (never exceeds maxInterval even with jitter).
	if d := adaptivePollDelay(5*time.Second, 0); d < 800*time.Millisecond || d > 1200*time.Millisecond {
		t.Fatalf("adaptivePollDelay(5s) = %v out of [800ms, 1200ms]", d)
	}
	if d := adaptivePollDelay(45*time.Second, 0); d < 1600*time.Millisecond || d > 2400*time.Millisecond {
		t.Fatalf("adaptivePollDelay(45s) = %v out of [1.6s, 2.4s]", d)
	}
	if d := adaptivePollDelay(3*time.Minute, 0); d < 4*time.Second || d > 6*time.Second {
		t.Fatalf("adaptivePollDelay(3m) = %v out of [4s, 6s]", d)
	}
	for range 50 {
		if d := adaptivePollDelay(3*time.Minute, 500*time.Millisecond); d < 400*time.Millisecond || d > 500*time.Millisecond {
			t.Fatalf("adaptivePollDelay(3m, max=500ms) = %v out of [400ms, 500ms]", d)
		}
	}
}

func TestAll31PublicRPCProtobufRoundTripAndConverters(t *testing.T) {
	ts := timestamppb.New(time.Date(2026, 6, 15, 12, 30, 0, 0, time.UTC))
	dur := durationpb.New(15 * time.Minute)
	emptyStr := ""
	branchScope := "branch:main"

	sampleFlow := &v1.Flow{
		Id:              "flow-1",
		WorkspaceId:     "ws-1",
		FlowRef:         "enactr://services/payments",
		DisplayName:     "Payments Release",
		Source:          "enactr",
		Owner:           "acme",
		Repo:            "payments",
		Path:            "services/payments",
		File:            "release.yaml",
		State:           "active",
		Health:          v1.FlowHealth_FLOW_HEALTH_PASSING,
		Concurrency:     2,
		OnDefaultBranch: true,
		Scheduled:       true,
		LastRunNumber:   42,
		LastRunAt:       ts,
		NextScheduledAt: ts,
		CreatedAt:       ts,
		UpdatedAt:       ts,
	}
	sampleInput := &v1.DispatchInput{
		Name:        "environment",
		Type:        "choice",
		Description: "Target environment",
		Required:    true,
		Default:     "staging",
		Options:     []string{"staging", "production"},
	}
	sampleResources := &v1.Resources{Cpu: "2", Memory: "4Gi"}
	sampleAction := &v1.Action{
		Id:                   "act-1",
		RunId:                "run-1",
		Key:                  "deploy-helm",
		Label:                "Deploy payments",
		ActionType:           "command",
		State:                "passed",
		Command:              "helm upgrade --install payments ./chart",
		Image:                "alpine:3.21",
		AgentQuery:           map[string]string{"cluster": "prod"},
		Env:                  map[string]string{"ENV": "prod"},
		DependsOn:            []string{"build"},
		ParentGroupId:        "grp-1",
		SortOrder:            3,
		ExitCode:             0,
		AgentId:              "agent-1",
		RetryCount:           1,
		MaxRetries:           3,
		Parallelism:          4,
		ParallelIndex:        2,
		Priority:             10,
		CreatedAt:            ts,
		StartedAt:            ts,
		FinishedAt:           ts,
		IsTerminal:           true,
		GeneratedByActionId:  "act-gen",
		Timeout:              dur,
		EnvironmentVariables: map[string]string{"A": "1"},
		Prompt:               "Confirm?",
		InputFields:          []*v1.DispatchInput{sampleInput},
		MatrixValues:         map[string]string{"arch": "arm64"},
		ErrorType:            "",
		ErrorReason:          "",
		Resources:            sampleResources,
	}
	sampleRun := &v1.Run{
		Id:                    "run-1",
		FlowId:                "flow-1",
		Number:                42,
		Attempt:               2,
		State:                 "passed",
		IsTerminal:            true,
		EventName:             "push",
		EventAction:           "opened",
		Ref:                   "refs/heads/main",
		RefName:               "main",
		RefType:               "branch",
		Sha:                   "abcdef1234567890",
		Message:               "release v1.2.3",
		DefinitionSha:         "defsha1",
		DefinitionBlobSha:     "blobsha1",
		HeadRef:               "feat/x",
		BaseRef:               "main",
		HeadSha:               "headsha1",
		PullRequestNumber:     17,
		HeadRepository:        "acme/payments",
		Actor:                 "alice",
		TriggeringActor:       "bob",
		Trusted:               true,
		Inputs:                map[string]string{"environment": "production"},
		TriggerId:             "trig-1",
		TriggeredAt:           ts,
		Env:                   map[string]string{"APP_ENV": "prod"},
		MetaData:              map[string]string{"release.version": "1.2.3"},
		CreatedAt:             ts,
		StartedAt:             ts,
		FinishedAt:            ts,
		ActorUserId:           "usr-1",
		TriggeringActorUserId: "usr-2",
	}
	sampleAnnotation := &v1.Annotation{
		Id:        "ann-1",
		RunId:     "run-1",
		ActionId:  "act-1",
		Style:     "success",
		Body:      "**Deployed** cleanly",
		CreatedAt: ts,
	}
	sampleMetadata := &v1.Metadata{
		FlowId:    "flow-1",
		Scope:     branchScope,
		Key:       "release.digest",
		Value:     "sha256:deadbeef",
		RunId:     "run-1",
		ActionId:  "act-1",
		CreatedAt: ts,
		UpdatedAt: ts,
	}
	sampleSecret := &v1.WorkspaceSecret{
		Id:          "sec-1",
		Name:        "GHCR_TOKEN",
		WorkspaceId: "ws-1",
		CreatedBy:   "usr-1",
		CreatedAt:   ts,
		UpdatedAt:   ts,
	}
	sampleSecretEvent := &v1.WorkspaceSecretEvent{
		Id:           1001,
		EventType:    "secret.read",
		SecretNames:  []string{"GHCR_TOKEN", "AWS_KEY"},
		ActorId:      "usr-1",
		ActionId:     "act-1",
		RunId:        "run-1",
		CreatedAt:    ts,
		ActorDisplay: "alice@acme.io",
		FlowName:     "Payments Release",
		RunNumber:    42,
		ActionLabel:  "Deploy payments",
	}
	sampleVariable := &v1.WorkspaceVariable{
		Id:          "var-1",
		Name:        "REGION",
		Value:       "us-east-1",
		WorkspaceId: "ws-1",
		CreatedBy:   "usr-1",
		CreatedAt:   ts,
		UpdatedAt:   ts,
	}

	// All 31 public RPC Request + Response pairs (62 messages) + auxiliary types.
	messages := []struct {
		name string
		msg  proto.Message
		dst  func() proto.Message
	}{
		// FlowService (7 RPCs)
		{"PutFlowRequest", &v1.PutFlowRequest{FlowRef: "enactr://ops/rel", Content: "actions:\n  - command: true\n"}, func() proto.Message { return &v1.PutFlowRequest{} }},
		{"PutFlowResponse", &v1.PutFlowResponse{Flow: sampleFlow, Sha: "sha1"}, func() proto.Message { return &v1.PutFlowResponse{} }},
		{"GetFlowSourceRequest", &v1.GetFlowSourceRequest{FlowRef: "enactr://ops/rel"}, func() proto.Message { return &v1.GetFlowSourceRequest{} }},
		{"GetFlowSourceResponse", &v1.GetFlowSourceResponse{Content: "name: x\n", Sha: "sha2"}, func() proto.Message { return &v1.GetFlowSourceResponse{} }},
		{"DeleteFlowRequest", &v1.DeleteFlowRequest{FlowRef: "enactr://ops/rel"}, func() proto.Message { return &v1.DeleteFlowRequest{} }},
		{"DeleteFlowResponse", &v1.DeleteFlowResponse{}, func() proto.Message { return &v1.DeleteFlowResponse{} }},
		{"DisableFlowRequest", &v1.DisableFlowRequest{FlowRef: "enactr://ops/rel", Reason: "freeze"}, func() proto.Message { return &v1.DisableFlowRequest{} }},
		{"DisableFlowResponse", &v1.DisableFlowResponse{Flow: sampleFlow}, func() proto.Message { return &v1.DisableFlowResponse{} }},
		{"EnableFlowRequest", &v1.EnableFlowRequest{FlowRef: "enactr://ops/rel"}, func() proto.Message { return &v1.EnableFlowRequest{} }},
		{"EnableFlowResponse", &v1.EnableFlowResponse{Flow: sampleFlow}, func() proto.Message { return &v1.EnableFlowResponse{} }},
		{"GetFlowRequest", &v1.GetFlowRequest{FlowRef: "enactr://ops/rel"}, func() proto.Message { return &v1.GetFlowRequest{} }},
		{"GetFlowResponse", &v1.GetFlowResponse{Flow: sampleFlow}, func() proto.Message { return &v1.GetFlowResponse{} }},
		{"ListFlowsRequest", &v1.ListFlowsRequest{
			PageSize:      25,
			PageToken:     "tok-1",
			Query:         "payments",
			Health:        []v1.FlowHealth{v1.FlowHealth_FLOW_HEALTH_RUNNING, v1.FlowHealth_FLOW_HEALTH_PASSING, v1.FlowHealth_FLOW_HEALTH_FAILING, v1.FlowHealth_FLOW_HEALTH_BLOCKED},
			IdleDays:      7,
			Sort:          v1.FlowSort_FLOW_SORT_LAST_RUN,
			RepositoryRef: "github://acme/payments",
		}, func() proto.Message { return &v1.ListFlowsRequest{} }},
		{"ListFlowsResponse", &v1.ListFlowsResponse{
			Flows:         []*v1.Flow{sampleFlow},
			NextPageToken: "tok-2",
			TotalCount:    1,
		}, func() proto.Message { return &v1.ListFlowsResponse{} }},

		// RunService (11 RPCs)
		{"CreateRunRequest", &v1.CreateRunRequest{FlowRef: "enactr://ops/rel", Ref: "main", Inputs: map[string]string{"env": "prod"}, Env: map[string]string{"K": "V"}, MetaData: map[string]string{"m": "1"}}, func() proto.Message { return &v1.CreateRunRequest{} }},
		{"CreateRunResponse", &v1.CreateRunResponse{Run: sampleRun}, func() proto.Message { return &v1.CreateRunResponse{} }},
		{"GetDispatchInputsRequest", &v1.GetDispatchInputsRequest{FlowRef: "enactr://ops/rel", Ref: "main"}, func() proto.Message { return &v1.GetDispatchInputsRequest{} }},
		{"GetDispatchInputsResponse", &v1.GetDispatchInputsResponse{Ref: "refs/heads/main", RefType: "branch", Sha: "abc", Inputs: []*v1.DispatchInput{sampleInput}}, func() proto.Message { return &v1.GetDispatchInputsResponse{} }},
		{"GetRunRequest", &v1.GetRunRequest{FlowRef: "enactr://ops/rel", RunNumber: 42}, func() proto.Message { return &v1.GetRunRequest{} }},
		{"GetRunResponse", &v1.GetRunResponse{
			Run: sampleRun,
			Graph: &v1.ActionGraph{Entries: []*v1.ActionGraphEntry{
				{Kind: v1.ActionGraphEntryKind_ACTION_GRAPH_ENTRY_KIND_ACTION, Level: 0, Action: sampleAction},
				{Kind: v1.ActionGraphEntryKind_ACTION_GRAPH_ENTRY_KIND_GROUP, Level: 1, AggregateState: "passed", Count: 2, Label: "Checks"},
				{Kind: v1.ActionGraphEntryKind_ACTION_GRAPH_ENTRY_KIND_FANOUT, Level: 1, FanoutKind: v1.ActionGraphFanoutKind_ACTION_GRAPH_FANOUT_KIND_MATRIX, AggregateState: "passed", AggregateStartedAt: ts, AggregateFinishedAt: ts, Count: 4, Label: "Matrix"},
				{Kind: v1.ActionGraphEntryKind_ACTION_GRAPH_ENTRY_KIND_EXPLICIT_WAIT, Level: 2},
				{Kind: v1.ActionGraphEntryKind_ACTION_GRAPH_ENTRY_KIND_IMPLICIT_CONVERGENCE, Level: 3, FanoutKind: v1.ActionGraphFanoutKind_ACTION_GRAPH_FANOUT_KIND_PARALLEL},
			}},
			CommitUrl:           "https://github.com/acme/payments/commit/abc",
			HeadCommitUrl:       "https://github.com/acme/payments/commit/def",
			PullRequestUrl:      "https://github.com/acme/payments/pull/17",
			SupersededActionIds: map[string]string{"act-old": "act-1"},
			Annotations:         []*v1.Annotation{sampleAnnotation},
		}, func() proto.Message { return &v1.GetRunResponse{} }},
		{"ListRunsRequest", &v1.ListRunsRequest{FlowRef: "enactr://ops/rel", State: "passed", PageSize: 20, PageToken: "p1"}, func() proto.Message { return &v1.ListRunsRequest{} }},
		{"ListRunsResponse", &v1.ListRunsResponse{Runs: []*v1.Run{sampleRun}, NextPageToken: "p2"}, func() proto.Message { return &v1.ListRunsResponse{} }},
		{"CancelRunRequest", &v1.CancelRunRequest{FlowRef: "enactr://ops/rel", RunNumber: 42}, func() proto.Message { return &v1.CancelRunRequest{} }},
		{"CancelRunResponse", &v1.CancelRunResponse{Run: sampleRun}, func() proto.Message { return &v1.CancelRunResponse{} }},
		{"RetryRunRequest", &v1.RetryRunRequest{FlowRef: "enactr://ops/rel", RunNumber: 42, FailedOnly: true}, func() proto.Message { return &v1.RetryRunRequest{} }},
		{"RetryRunResponse", &v1.RetryRunResponse{Run: sampleRun}, func() proto.Message { return &v1.RetryRunResponse{} }},
		{"ApproveRunRequest", &v1.ApproveRunRequest{RunRef: "github://acme/payments/ci.yaml#17"}, func() proto.Message { return &v1.ApproveRunRequest{} }},
		{"ApproveRunResponse", &v1.ApproveRunResponse{Run: sampleRun}, func() proto.Message { return &v1.ApproveRunResponse{} }},
		{"UnblockActionRequest", &v1.UnblockActionRequest{ActionId: "act-gate", Fields: map[string]string{"change_ticket": "CHG-1001"}}, func() proto.Message { return &v1.UnblockActionRequest{} }},
		{"UnblockActionResponse", &v1.UnblockActionResponse{Action: sampleAction}, func() proto.Message { return &v1.UnblockActionResponse{} }},
		{"SetMetaDataRequest", &v1.SetMetaDataRequest{RunId: "run-1", Key: "release.tag", Value: "v1.2.3"}, func() proto.Message { return &v1.SetMetaDataRequest{} }},
		{"SetMetaDataResponse", &v1.SetMetaDataResponse{}, func() proto.Message { return &v1.SetMetaDataResponse{} }},
		{"GetMetaDataRequest", &v1.GetMetaDataRequest{RunId: "run-1", Key: "release.tag"}, func() proto.Message { return &v1.GetMetaDataRequest{} }},
		{"GetMetaDataResponse", &v1.GetMetaDataResponse{Value: "v1.2.3"}, func() proto.Message { return &v1.GetMetaDataResponse{} }},
		{"CreateAnnotationRequest", &v1.CreateAnnotationRequest{RunId: "run-1", ActionId: "act-1", Style: "info", Body: "Summary"}, func() proto.Message { return &v1.CreateAnnotationRequest{} }},
		{"CreateAnnotationResponse", &v1.CreateAnnotationResponse{Annotation: sampleAnnotation}, func() proto.Message { return &v1.CreateAnnotationResponse{} }},

		// MetadataService (3 RPCs)
		{"GetMetadataRequest", &v1.GetMetadataRequest{FlowRef: "enactr://ops/rel", Key: "release.digest", Scope: &branchScope}, func() proto.Message { return &v1.GetMetadataRequest{} }},
		{"GetMetadataResponse", &v1.GetMetadataResponse{Metadata: sampleMetadata}, func() proto.Message { return &v1.GetMetadataResponse{} }},
		{"ListMetadataRequest", &v1.ListMetadataRequest{FlowRef: "enactr://ops/rel", Scope: &emptyStr}, func() proto.Message { return &v1.ListMetadataRequest{} }},
		{"ListMetadataResponse", &v1.ListMetadataResponse{Metadata: []*v1.Metadata{sampleMetadata}}, func() proto.Message { return &v1.ListMetadataResponse{} }},
		{"DeleteMetadataRequest", &v1.DeleteMetadataRequest{FlowRef: "enactr://ops/rel", Key: "release.digest", Scope: nil}, func() proto.Message { return &v1.DeleteMetadataRequest{} }},
		{"DeleteMetadataResponse", &v1.DeleteMetadataResponse{}, func() proto.Message { return &v1.DeleteMetadataResponse{} }},

		// SecretService (4 RPCs)
		{"PutSecretRequest", &v1.PutSecretRequest{Name: "GHCR_TOKEN", Value: []byte("secret-bytes")}, func() proto.Message { return &v1.PutSecretRequest{} }},
		{"PutSecretResponse", &v1.PutSecretResponse{Secret: sampleSecret}, func() proto.Message { return &v1.PutSecretResponse{} }},
		{"ListSecretsRequest", &v1.ListSecretsRequest{}, func() proto.Message { return &v1.ListSecretsRequest{} }},
		{"ListSecretsResponse", &v1.ListSecretsResponse{Secrets: []*v1.WorkspaceSecret{sampleSecret}}, func() proto.Message { return &v1.ListSecretsResponse{} }},
		{"DeleteSecretRequest", &v1.DeleteSecretRequest{Name: "GHCR_TOKEN"}, func() proto.Message { return &v1.DeleteSecretRequest{} }},
		{"DeleteSecretResponse", &v1.DeleteSecretResponse{}, func() proto.Message { return &v1.DeleteSecretResponse{} }},
		{"ListSecretEventsRequest", &v1.ListSecretEventsRequest{Name: "GHCR_TOKEN", Limit: 50, BeforeId: 9999}, func() proto.Message { return &v1.ListSecretEventsRequest{} }},
		{"ListSecretEventsResponse", &v1.ListSecretEventsResponse{Events: []*v1.WorkspaceSecretEvent{sampleSecretEvent}}, func() proto.Message { return &v1.ListSecretEventsResponse{} }},

		// VariableService (4 RPCs)
		{"PutVariableRequest", &v1.PutVariableRequest{Name: "REGION", Value: "us-east-1"}, func() proto.Message { return &v1.PutVariableRequest{} }},
		{"PutVariableResponse", &v1.PutVariableResponse{Variable: sampleVariable}, func() proto.Message { return &v1.PutVariableResponse{} }},
		{"GetVariableRequest", &v1.GetVariableRequest{Name: "REGION"}, func() proto.Message { return &v1.GetVariableRequest{} }},
		{"GetVariableResponse", &v1.GetVariableResponse{Variable: sampleVariable}, func() proto.Message { return &v1.GetVariableResponse{} }},
		{"ListVariablesRequest", &v1.ListVariablesRequest{}, func() proto.Message { return &v1.ListVariablesRequest{} }},
		{"ListVariablesResponse", &v1.ListVariablesResponse{Variables: []*v1.WorkspaceVariable{sampleVariable}}, func() proto.Message { return &v1.ListVariablesResponse{} }},
		{"DeleteVariableRequest", &v1.DeleteVariableRequest{Name: "REGION"}, func() proto.Message { return &v1.DeleteVariableRequest{} }},
		{"DeleteVariableResponse", &v1.DeleteVariableResponse{}, func() proto.Message { return &v1.DeleteVariableResponse{} }},

		// ActionContextService (2 RPCs)
		{"UploadActionsRequest", &runtimev1.UploadActionsRequest{RunId: "run-1", ActionId: "act-1", ActionsYaml: "actions:\n  - command: echo hi\n"}, func() proto.Message { return &runtimev1.UploadActionsRequest{} }},
		{"UploadActionsResponse", &runtimev1.UploadActionsResponse{ActionsCreated: 1, InsertedActions: []*v1.Action{sampleAction}}, func() proto.Message { return &runtimev1.UploadActionsResponse{} }},
		{"RuntimeSetMetadataRequest", &runtimev1.SetMetadataRequest{Key: "release.digest", Value: "sha256:deadbeef"}, func() proto.Message { return &runtimev1.SetMetadataRequest{} }},
		{"RuntimeSetMetadataResponse", &runtimev1.SetMetadataResponse{Metadata: sampleMetadata}, func() proto.Message { return &runtimev1.SetMetadataResponse{} }},

		// Additional entity messages
		{"Resources", sampleResources, func() proto.Message { return &v1.Resources{} }},
	}

	// Verify we covered all 31 RPCs (62 req/resp messages) + 1 extra = 63 messages.
	if len(messages) != 63 {
		t.Fatalf("expected 63 protobuf round-trip test cases, got %d", len(messages))
	}

	for _, tc := range messages {
		t.Run(tc.name, func(t *testing.T) {
			raw, err := proto.Marshal(tc.msg)
			if err != nil {
				t.Fatalf("proto.Marshal(%s): %v", tc.name, err)
			}
			got := tc.dst()
			if err := proto.Unmarshal(raw, got); err != nil {
				t.Fatalf("proto.Unmarshal(%s): %v", tc.name, err)
			}
			if !proto.Equal(tc.msg, got) {
				t.Fatalf("%s round-trip mismatch:\ngot:  %v\nwant: %v", tc.name, got, tc.msg)
			}
		})
	}

	// Explicit optional proto3 Scope presence round-trip: nil vs "" vs "branch:main".
	t.Run("optional proto3 Scope presence", func(t *testing.T) {
		for _, tc := range []struct {
			name    string
			scope   *string
			wantNil bool
			wantVal string
		}{
			{"nil omitted", nil, true, ""},
			{"empty global scope", GlobalScope(), false, ""},
			{"explicit branch scope", &branchScope, false, "branch:main"},
		} {
			req := &v1.GetMetadataRequest{FlowRef: "enactr://ops/rel", Key: "k", Scope: tc.scope}
			raw, err := proto.Marshal(req)
			if err != nil {
				t.Fatalf("%s marshal: %v", tc.name, err)
			}
			var decoded v1.GetMetadataRequest
			if err := proto.Unmarshal(raw, &decoded); err != nil {
				t.Fatalf("%s unmarshal: %v", tc.name, err)
			}
			if (decoded.Scope == nil) != tc.wantNil {
				t.Fatalf("%s decoded.Scope == nil is %v, want %v", tc.name, decoded.Scope == nil, tc.wantNil)
			}
			if decoded.GetScope() != tc.wantVal {
				t.Fatalf("%s decoded.GetScope() = %q, want %q", tc.name, decoded.GetScope(), tc.wantVal)
			}
		}
	})

	// Domain converter round-trip & nil-safety checks.
	t.Run("proto to domain converters", func(t *testing.T) {
		if flowFromProto(nil) != nil || runFromProto(nil) != nil || ActionFromProto(nil) != nil ||
			AnnotationFromProto(nil) != nil || MetadataFromProto(nil) != nil ||
			secretFromProto(nil) != nil || secretEventFromProto(nil) != nil ||
			variableFromProto(nil) != nil || dispatchInputFromProto(nil) != nil {
			t.Fatal("nil proto inputs must return nil domain pointers")
		}
		f := flowFromProto(sampleFlow)
		if f.FlowRef != sampleFlow.FlowRef || f.Health != FlowHealthPassing || !f.LastRunAt.Equal(ts.AsTime()) {
			t.Fatalf("flowFromProto mismatch: %+v", f)
		}
		r := runFromProto(sampleRun)
		if r.Number != 42 || !r.IsTerminal || !r.Trusted || r.Inputs["environment"] != "production" {
			t.Fatalf("runFromProto mismatch: %+v", r)
		}
		a := ActionFromProto(sampleAction)
		if a.Key != "deploy-helm" || a.Timeout != 15*time.Minute || a.Resources.CPU != "2" || len(a.InputFields) != 1 {
			t.Fatalf("ActionFromProto mismatch: %+v", a)
		}
		ann := AnnotationFromProto(sampleAnnotation)
		if ann.Style != AnnotationSuccess || ann.Body != sampleAnnotation.Body {
			t.Fatalf("AnnotationFromProto mismatch: %+v", ann)
		}
		meta := MetadataFromProto(sampleMetadata)
		if meta.Scope != branchScope || meta.Key != "release.digest" {
			t.Fatalf("MetadataFromProto mismatch: %+v", meta)
		}
		sec := secretFromProto(sampleSecret)
		if sec.Name != "GHCR_TOKEN" {
			t.Fatalf("secretFromProto mismatch: %+v", sec)
		}
		ev := secretEventFromProto(sampleSecretEvent)
		if ev.ID != 1001 || len(ev.SecretNames) != 2 || ev.RunNumber != 42 {
			t.Fatalf("secretEventFromProto mismatch: %+v", ev)
		}
		v := variableFromProto(sampleVariable)
		if v.Name != "REGION" || v.Value != "us-east-1" {
			t.Fatalf("variableFromProto mismatch: %+v", v)
		}
	})
}
