package actionctx

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"connectrpc.com/connect"

	enactr "github.com/enactr/sdk-go"
	"github.com/enactr/sdk-go/flow"
	runtimev1 "github.com/enactr/sdk-go/gen/enactr/runtime/v1"
	"github.com/enactr/sdk-go/gen/enactr/runtime/v1/runtimev1connect"
	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
	"github.com/enactr/sdk-go/internal/wire"
)

func clearActionEnv(t *testing.T) {
	t.Helper()
	keys := []string{
		"ENACTR_TOKEN", "ENACTR_ACTION_TOKEN", "ENACTR_SERVER_URL", "ENACTR_URL",
		"ENACTR_RUN_ID", "ENACTR_RUN_NUMBER", "ENACTR_RUN_ATTEMPT",
		"ENACTR_RUN_MESSAGE", "ENACTR_RUN_URL",
		"ENACTR_ACTION_ID", "ENACTR_ACTION_KEY", "ENACTR_LABEL",
		"ENACTR_FLOW_ID", "ENACTR_FLOW", "ENACTR_FLOW_REF", "ENACTR_FLOW_SHA",
		"ENACTR_WORKSPACE", "ENACTR_COMMIT", "ENACTR_SHA",
		"ENACTR_BRANCH", "ENACTR_REF", "ENACTR_REF_NAME", "ENACTR_REF_TYPE",
		"ENACTR_TAG", "ENACTR_PR_NUMBER", "ENACTR_PULL_REQUEST",
		"ENACTR_TRUSTED", "ENACTR_CACHE_DIR",
		"ENACTR_INPUTS", "ENACTR_UNBLOCK_INPUTS",
		"ENACTR_EVENT_NAME", "ENACTR_EVENT_ACTION", "ENACTR_EVENT_PATH",
		"ENACTR_BASE_REF", "ENACTR_HEAD_REF", "ENACTR_HEAD_SHA",
		"ENACTR_REPOSITORY", "ENACTR_REPOSITORY_OWNER", "ENACTR_REPOSITORY_ID",
		"ENACTR_REPOSITORY_URL", "ENACTR_REPOSITORY_SSH_URL",
		"ENACTR_ACTOR", "ENACTR_TRIGGERING_ACTOR",
		"ENACTR_PARALLEL_JOB", "ENACTR_PARALLEL_JOB_COUNT",
		"ENACTR_AGENT_ID", "ENACTR_AGENT_NAME",
	}
	for _, k := range keys {
		t.Setenv(k, "")
	}
}

func TestFromEnvAll18VarsAndAliases(t *testing.T) {
	clearActionEnv(t)

	// Set all 18 primary ENACTR_* variables using ENACTR_URL, ENACTR_COMMIT, ENACTR_BRANCH, ENACTR_PR_NUMBER.
	t.Setenv("ENACTR_URL", "https://api.enactr.io///")
	t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.action_jwt_secret.sig")
	t.Setenv("ENACTR_RUN_ID", "run-abc-123")
	t.Setenv("ENACTR_RUN_NUMBER", "42")
	t.Setenv("ENACTR_RUN_ATTEMPT", "2")
	t.Setenv("ENACTR_ACTION_ID", "act-xyz-789")
	t.Setenv("ENACTR_ACTION_KEY", "deploy-prod")
	t.Setenv("ENACTR_FLOW_ID", "flow-001")
	t.Setenv("ENACTR_FLOW_REF", "enactr://services/payments")
	t.Setenv("ENACTR_WORKSPACE", "acme-prod")
	t.Setenv("ENACTR_COMMIT", "deadbeef1234567890")
	t.Setenv("ENACTR_BRANCH", "main")
	t.Setenv("ENACTR_TAG", "v1.4.0")
	t.Setenv("ENACTR_PR_NUMBER", "108")
	t.Setenv("ENACTR_TRUSTED", "true")
	t.Setenv("ENACTR_CACHE_DIR", "/var/cache/enactr")
	t.Setenv("ENACTR_INPUTS", `{"env":"production","replicas":3,"dry_run":false,"empty":null,"tags":["a","b"],"nested":{"region":"us-east-1"}}`)
	t.Setenv("ENACTR_UNBLOCK_INPUTS", `{"change_ticket":"CHG-999","approved":true,"priority":1,"reviewers":["alice","bob"],"meta":{"risk":"low"}}`)

	// Additional runtime metadata fields.
	t.Setenv("ENACTR_FLOW", "Payments Release")
	t.Setenv("ENACTR_FLOW_SHA", "flowsha99")
	t.Setenv("ENACTR_RUN_MESSAGE", "ship payments v1.4.0")
	t.Setenv("ENACTR_RUN_URL", "https://app.enactr.io/acme-prod/runs/42")
	t.Setenv("ENACTR_LABEL", "Deploy prod")
	t.Setenv("ENACTR_REF", "refs/heads/main")
	t.Setenv("ENACTR_REF_TYPE", "branch")
	t.Setenv("ENACTR_EVENT_NAME", "pull_request")
	t.Setenv("ENACTR_EVENT_ACTION", "synchronize")
	t.Setenv("ENACTR_BASE_REF", "main")
	t.Setenv("ENACTR_HEAD_REF", "feat/checkout")
	t.Setenv("ENACTR_HEAD_SHA", "cafebabe")
	t.Setenv("ENACTR_REPOSITORY", "acme/payments")
	t.Setenv("ENACTR_REPOSITORY_OWNER", "acme")
	t.Setenv("ENACTR_REPOSITORY_ID", "repo-7")
	t.Setenv("ENACTR_REPOSITORY_URL", "https://github.com/acme/payments")
	t.Setenv("ENACTR_REPOSITORY_SSH_URL", "git@github.com:acme/payments.git")
	t.Setenv("ENACTR_ACTOR", "alice")
	t.Setenv("ENACTR_TRIGGERING_ACTOR", "bob")
	t.Setenv("ENACTR_PARALLEL_JOB", "2")
	t.Setenv("ENACTR_PARALLEL_JOB_COUNT", "4")
	t.Setenv("ENACTR_AGENT_ID", "agent-01")
	t.Setenv("ENACTR_AGENT_NAME", "k8s-prod-1")

	ac, err := FromEnv(
		nil,
		WithHTTPClient(&http.Client{Timeout: 10 * time.Second}),
		WithTimeout(20*time.Second),
		WithConnectOptions(connect.WithGRPC()),
		withRetryPolicy(wire.DefaultRetryPolicy()),
	)
	if err != nil {
		t.Fatalf("FromEnv unexpected error: %v", err)
	}

	// Assert all 18 primary fields.
	if ac.serverURL != "https://api.enactr.io" {
		t.Fatalf("serverURL = %q, want https://api.enactr.io", ac.serverURL)
	}
	if ac.RunID != "run-abc-123" || ac.RunNumber != 42 || ac.RunAttempt != 2 {
		t.Fatalf("run fields mismatch: id=%q num=%d attempt=%d", ac.RunID, ac.RunNumber, ac.RunAttempt)
	}
	if ac.ActionID != "act-xyz-789" || ac.ActionKey != "deploy-prod" {
		t.Fatalf("action fields mismatch: id=%q key=%q", ac.ActionID, ac.ActionKey)
	}
	if ac.FlowID != "flow-001" || ac.FlowRef != "enactr://services/payments" {
		t.Fatalf("flow fields mismatch: id=%q ref=%q", ac.FlowID, ac.FlowRef)
	}
	if ac.Workspace != "acme-prod" || ac.SHA != "deadbeef1234567890" || ac.RefName != "main" {
		t.Fatalf("workspace/git mismatch: ws=%q sha=%q refName=%q", ac.Workspace, ac.SHA, ac.RefName)
	}
	if ac.Tag != "v1.4.0" || ac.PullRequest != 108 || !ac.Trusted || ac.CacheDir != "/var/cache/enactr" {
		t.Fatalf("tag/pr/trusted/cache mismatch: tag=%q pr=%d trusted=%v cache=%q", ac.Tag, ac.PullRequest, ac.Trusted, ac.CacheDir)
	}

	// Assert typed JSON Inputs (strings, numbers, booleans, null, arrays, nested objects).
	wantInputs := map[string]string{
		"env":      "production",
		"replicas": "3",
		"dry_run":  "false",
		"empty":    "",
		"tags":     `["a","b"]`,
		"nested":   `{"region":"us-east-1"}`,
	}
	for k, want := range wantInputs {
		if got := ac.Inputs[k]; got != want {
			t.Fatalf("Inputs[%q] = %q, want %q", k, got, want)
		}
	}

	// Assert typed JSON UnblockInputs.
	wantUnblock := map[string]string{
		"change_ticket": "CHG-999",
		"approved":      "true",
		"priority":      "1",
		"reviewers":     `["alice","bob"]`,
		"meta":          `{"risk":"low"}`,
	}
	for k, want := range wantUnblock {
		if got := ac.UnblockInputs[k]; got != want {
			t.Fatalf("UnblockInputs[%q] = %q, want %q", k, got, want)
		}
	}

	// Assert additional runtime metadata fields.
	if ac.Flow != "Payments Release" || ac.FlowSHA != "flowsha99" || ac.RunMessage != "ship payments v1.4.0" ||
		ac.RunURL != "https://app.enactr.io/acme-prod/runs/42" || ac.Label != "Deploy prod" ||
		ac.Ref != "refs/heads/main" || ac.RefType != "branch" || ac.EventName != "pull_request" ||
		ac.EventAction != "synchronize" || ac.BaseRef != "main" || ac.HeadRef != "feat/checkout" ||
		ac.HeadSHA != "cafebabe" || ac.Repository != "acme/payments" || ac.RepositoryOwner != "acme" ||
		ac.RepositoryID != "repo-7" || ac.RepositoryURL != "https://github.com/acme/payments" ||
		ac.RepositorySSHURL != "git@github.com:acme/payments.git" || ac.Actor != "alice" ||
		ac.TriggeringActor != "bob" || ac.ParallelJob != 2 || ac.ParallelJobCount != 4 ||
		ac.AgentID != "agent-01" || ac.AgentName != "k8s-prod-1" {
		t.Fatalf("additional env fields mismatch: %+v", ac)
	}

	// Verify ENACTR_SERVER_URL / ENACTR_SHA / ENACTR_REF_NAME / ENACTR_PULL_REQUEST precedence.
	t.Setenv("ENACTR_SERVER_URL", "http://127.0.0.1:8080")
	t.Setenv("ENACTR_SHA", "primary_sha")
	t.Setenv("ENACTR_REF_NAME", "release/v1")
	t.Setenv("ENACTR_PULL_REQUEST", "202")
	ac2, err := FromEnv()
	if err != nil {
		t.Fatalf("FromEnv alias precedence error: %v", err)
	}
	if ac2.serverURL != "http://127.0.0.1:8080" || ac2.SHA != "primary_sha" || ac2.RefName != "release/v1" || ac2.PullRequest != 202 {
		t.Fatalf("precedence mismatch: url=%q sha=%q ref=%q pr=%d", ac2.serverURL, ac2.SHA, ac2.RefName, ac2.PullRequest)
	}
}

func TestFromEnvTrustedVariantsAndInvalidIntegers(t *testing.T) {
	for _, tc := range []struct {
		raw  string
		want bool
	}{
		{"true", true},
		{"TRUE", true},
		{"1", true},
		{"yes", true},
		{"YES", true},
		{"false", false},
		{"0", false},
		{"no", false},
		{"", false},
		{"garbage", false},
	} {
		t.Run("trusted="+tc.raw, func(t *testing.T) {
			clearActionEnv(t)
			t.Setenv("ENACTR_URL", "http://localhost:8080")
			t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.tok.sig")
			t.Setenv("ENACTR_TRUSTED", tc.raw)
			ac, err := FromEnv()
			if err != nil {
				t.Fatalf("FromEnv unexpected error: %v", err)
			}
			if ac.Trusted != tc.want {
				t.Fatalf("Trusted(%q) = %v, want %v", tc.raw, ac.Trusted, tc.want)
			}
		})
	}

	t.Run("invalid integers fall back to zero without error", func(t *testing.T) {
		clearActionEnv(t)
		t.Setenv("ENACTR_URL", "http://[::1]:8080")
		t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.tok.sig")
		t.Setenv("ENACTR_RUN_NUMBER", "not-an-int")
		t.Setenv("ENACTR_RUN_ATTEMPT", "1.5")
		t.Setenv("ENACTR_PR_NUMBER", "abc")
		t.Setenv("ENACTR_PARALLEL_JOB", "NaN")
		ac, err := FromEnv()
		if err != nil {
			t.Fatalf("FromEnv unexpected error: %v", err)
		}
		if ac.RunNumber != 0 || ac.RunAttempt != 0 || ac.PullRequest != 0 || ac.ParallelJob != 0 {
			t.Fatalf("expected zero fallback on invalid ints, got run=%d attempt=%d pr=%d job=%d",
				ac.RunNumber, ac.RunAttempt, ac.PullRequest, ac.ParallelJob)
		}
	})
}

func TestFromEnvErrorCases(t *testing.T) {
	t.Run("missing ENACTR_ACTION_TOKEN", func(t *testing.T) {
		clearActionEnv(t)
		t.Setenv("ENACTR_URL", "https://api.enactr.io")
		if _, err := FromEnv(); !enactr.IsConfig(err) {
			t.Fatalf("expected CodeConfig, got %v", err)
		}
	})

	t.Run("dual token ENACTR_TOKEN and ENACTR_ACTION_TOKEN rejected", func(t *testing.T) {
		clearActionEnv(t)
		t.Setenv("ENACTR_URL", "https://api.enactr.io")
		t.Setenv("ENACTR_TOKEN", "en_api_tok")
		t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.action.tok")
		if _, err := FromEnv(); !enactr.IsConfig(err) {
			t.Fatalf("expected CodeConfig, got %v", err)
		}
	})

	t.Run("missing URL", func(t *testing.T) {
		clearActionEnv(t)
		t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.action.tok")
		if _, err := FromEnv(); !enactr.IsConfig(err) {
			t.Fatalf("expected CodeConfig, got %v", err)
		}
	})

	t.Run("non-loopback http URL rejected unless WithAllowInsecureHTTP", func(t *testing.T) {
		clearActionEnv(t)
		t.Setenv("ENACTR_URL", "http://api.enactr.io")
		t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.action.tok")
		if _, err := FromEnv(); !enactr.IsConfig(err) {
			t.Fatalf("expected CodeConfig for non-loopback http, got %v", err)
		}
		if _, err := FromEnv(WithAllowInsecureHTTP()); err != nil {
			t.Fatalf("expected WithAllowInsecureHTTP to allow http://api.enactr.io, got %v", err)
		}
	})

	t.Run("malformed and non-object JSON in ENACTR_INPUTS and ENACTR_UNBLOCK_INPUTS", func(t *testing.T) {
		badPayloads := []string{
			"{not-json",
			`["array","not","object"]`,
			`"plain string"`,
			`123`,
			`null`,
		}
		for _, envKey := range []string{"ENACTR_INPUTS", "ENACTR_UNBLOCK_INPUTS"} {
			for _, payload := range badPayloads {
				clearActionEnv(t)
				t.Setenv("ENACTR_URL", "https://api.enactr.io")
				t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.action.tok")
				t.Setenv(envKey, payload)
				if _, err := FromEnv(); !enactr.IsConfig(err) {
					t.Fatalf("%s=%s: expected CodeConfig, got %v", envKey, payload, err)
				}
			}
		}
	})
}

func TestActionContextRedactionAndReadEvent(t *testing.T) {
	const secretActionTok = "eyJhbGciOiJFUzI1NiJ9.SENSITIVE_ACTION_TOKEN_9876.sig"
	clearActionEnv(t)
	t.Setenv("ENACTR_URL", "https://api.enactr.io")
	t.Setenv("ENACTR_ACTION_TOKEN", secretActionTok)
	t.Setenv("ENACTR_RUN_ID", "run-1")
	t.Setenv("ENACTR_ACTION_ID", "act-1")

	ac, err := FromEnv()
	if err != nil {
		t.Fatalf("FromEnv unexpected error: %v", err)
	}

	for label, rendered := range map[string]string{
		"Sprint":   fmt.Sprint(ac),
		"%v":       fmt.Sprintf("%v", ac),
		"%+v":      fmt.Sprintf("%+v", ac),
		"%#v":      fmt.Sprintf("%#v", ac),
		"LogValue": fmt.Sprint(ac.LogValue()),
	} {
		if strings.Contains(rendered, secretActionTok) {
			t.Fatalf("%s leaked ENACTR_ACTION_TOKEN: %s", label, rendered)
		}
		if !strings.Contains(rendered, "[REDACTED]") {
			t.Fatalf("%s missing [REDACTED]: %s", label, rendered)
		}
	}

	// ReadEvent: missing path -> IsNotFound.
	var dst map[string]any
	if err := ac.ReadEvent(&dst); !enactr.IsNotFound(err) {
		t.Fatalf("ReadEvent with empty EventPath expected IsNotFound, got %v", err)
	}

	// ReadEvent: real temp file.
	eventFile := filepath.Join(t.TempDir(), "event.json")
	if err := os.WriteFile(eventFile, []byte(`{"ref":"refs/heads/main","number":7}`), 0o644); err != nil {
		t.Fatalf("write event file: %v", err)
	}
	ac.EventPath = eventFile
	var ev struct {
		Ref    string `json:"ref"`
		Number int    `json:"number"`
	}
	if err := ac.ReadEvent(&ev); err != nil {
		t.Fatalf("ReadEvent valid file failed: %v", err)
	}
	if ev.Ref != "refs/heads/main" || ev.Number != 7 {
		t.Fatalf("ReadEvent decoded unexpected payload: %+v", ev)
	}

	// ReadEvent: malformed JSON file.
	badFile := filepath.Join(t.TempDir(), "bad.json")
	if err := os.WriteFile(badFile, []byte(`{invalid`), 0o644); err != nil {
		t.Fatalf("write bad event file: %v", err)
	}
	ac.EventPath = badFile
	if err := ac.ReadEvent(&ev); err == nil {
		t.Fatal("ReadEvent on invalid JSON expected error")
	}
}

func TestActionContextClientSideValidationNoNetwork(t *testing.T) {
	clearActionEnv(t)
	t.Setenv("ENACTR_URL", "https://api.enactr.io")
	t.Setenv("ENACTR_ACTION_TOKEN", "eyJ.action.local_check")
	t.Setenv("ENACTR_RUN_ID", "run-1")
	t.Setenv("ENACTR_ACTION_ID", "act-1")

	ac, err := FromEnv()
	if err != nil {
		t.Fatalf("FromEnv unexpected error: %v", err)
	}
	ctx := context.Background()

	// SetFlowMetadata invalid keys.
	for _, badKey := range []string{
		"",
		".leading",
		"-leading",
		"has space",
		"bad/slash",
		strings.Repeat("a", wire.MaxMetadataKeyLen+1),
	} {
		if _, err := ac.SetFlowMetadata(ctx, badKey, "ok"); !enactr.IsInvalidArgument(err) {
			t.Fatalf("SetFlowMetadata(%q) expected IsInvalidArgument, got %v", badKey, err)
		}
		if _, err := ac.GetFlowMetadata(ctx, "", badKey, nil); !enactr.IsInvalidArgument(err) {
			t.Fatalf("GetFlowMetadata(%q) expected IsInvalidArgument, got %v", badKey, err)
		}
		if err := ac.SetRunMetadata(ctx, badKey, "ok"); !enactr.IsInvalidArgument(err) {
			t.Fatalf("SetRunMetadata(%q) expected IsInvalidArgument, got %v", badKey, err)
		}
	}
	if _, err := ac.GetRunMetadata(ctx, ""); !enactr.IsInvalidArgument(err) {
		t.Fatalf("GetRunMetadata(\"\") expected IsInvalidArgument, got %v", err)
	}
	if _, err := ac.GetFlowMetadata(ctx, "not-a-flow-ref", "valid.key", nil); !enactr.IsInvalidArgument(err) {
		t.Fatalf("GetFlowMetadata bad flowRef expected IsInvalidArgument, got %v", err)
	}
	if _, err := ac.ListFlowMetadata(ctx, "not-a-flow-ref", nil); !enactr.IsInvalidArgument(err) {
		t.Fatalf("ListFlowMetadata bad flowRef expected IsInvalidArgument, got %v", err)
	}
	if err := ac.SetRunMetadata(ctx, "valid.key", strings.Repeat("x", wire.MaxMetadataValueBytes+1)); !enactr.IsInvalidArgument(err) {
		t.Fatalf("SetRunMetadata >32 KiB expected IsInvalidArgument, got %v", err)
	}
	if err := ac.SetRunMetadata(ctx, "valid.key", string([]byte{0xff, 0xfe})); !enactr.IsInvalidArgument(err) {
		t.Fatalf("SetRunMetadata invalid UTF-8 expected IsInvalidArgument, got %v", err)
	}

	// SetFlowMetadata >32 KiB value and invalid UTF-8.
	if _, err := ac.SetFlowMetadata(ctx, "valid.key", strings.Repeat("x", wire.MaxMetadataValueBytes+1)); !enactr.IsInvalidArgument(err) {
		t.Fatalf("SetFlowMetadata >32 KiB expected IsInvalidArgument, got %v", err)
	}
	if _, err := ac.SetFlowMetadata(ctx, "valid.key", string([]byte{0xff, 0xfe})); !enactr.IsInvalidArgument(err) {
		t.Fatalf("SetFlowMetadata invalid UTF-8 expected IsInvalidArgument, got %v", err)
	}

	// UploadActionsYAML empty string.
	if _, err := ac.UploadActionsYAML(ctx, ""); !enactr.IsInvalidArgument(err) {
		t.Fatalf("UploadActionsYAML(\"\") expected IsInvalidArgument, got %v", err)
	}

	// UploadActions offline structural rejections (never hits network).
	badSlices := []struct {
		name string
		acts []flow.Action
	}{
		{"empty slice", nil},
		{"duplicate keys", []flow.Action{
			flow.Command("a").Key("dup").Run("echo a"),
			flow.Command("b").Key("dup").Run("echo b"),
		}},
		{"dependency cycle", []flow.Action{
			flow.Command("a").Key("a").DependsOn("b").Run("echo a"),
			flow.Command("b").Key("b").DependsOn("a").Run("echo b"),
		}},
		{"nested group", []flow.Action{
			flow.Group("outer", flow.Group("inner", flow.Command("c").Run("true"))),
		}},
	}
	for _, tc := range badSlices {
		t.Run("UploadActions "+tc.name, func(t *testing.T) {
			_, err := ac.UploadActions(ctx, tc.acts)
			var ve *flow.ValidationError
			if !errors.As(err, &ve) {
				t.Fatalf("UploadActions(%s) expected *flow.ValidationError, got %T (%v)", tc.name, err, err)
			}
		})
	}
}

type mockActionCtxHandler struct {
	runtimev1connect.UnimplementedActionContextServiceHandler
	uploadActions func(context.Context, *connect.Request[runtimev1.UploadActionsRequest]) (*connect.Response[runtimev1.UploadActionsResponse], error)
	setMetadata   func(context.Context, *connect.Request[runtimev1.SetMetadataRequest]) (*connect.Response[runtimev1.SetMetadataResponse], error)
}

func (m *mockActionCtxHandler) UploadActions(ctx context.Context, req *connect.Request[runtimev1.UploadActionsRequest]) (*connect.Response[runtimev1.UploadActionsResponse], error) {
	if m.uploadActions != nil {
		return m.uploadActions(ctx, req)
	}
	return connect.NewResponse(&runtimev1.UploadActionsResponse{
		ActionsCreated:  1,
		InsertedActions: []*v1.Action{{Id: "ins-1", Key: "dyn-1", Label: "Dynamic"}},
	}), nil
}

func (m *mockActionCtxHandler) SetMetadata(ctx context.Context, req *connect.Request[runtimev1.SetMetadataRequest]) (*connect.Response[runtimev1.SetMetadataResponse], error) {
	if m.setMetadata != nil {
		return m.setMetadata(ctx, req)
	}
	return connect.NewResponse(&runtimev1.SetMetadataResponse{
		Metadata: &v1.Metadata{FlowId: "flow-1", Scope: "branch:main", Key: req.Msg.GetKey(), Value: req.Msg.GetValue()},
	}), nil
}

type mockActionRunHandler struct {
	enactrv1connect.UnimplementedRunServiceHandler
	setMetaData      func(context.Context, *connect.Request[v1.SetMetaDataRequest]) (*connect.Response[v1.SetMetaDataResponse], error)
	getMetaData      func(context.Context, *connect.Request[v1.GetMetaDataRequest]) (*connect.Response[v1.GetMetaDataResponse], error)
	createAnnotation func(context.Context, *connect.Request[v1.CreateAnnotationRequest]) (*connect.Response[v1.CreateAnnotationResponse], error)
}

func (m *mockActionRunHandler) SetMetaData(ctx context.Context, req *connect.Request[v1.SetMetaDataRequest]) (*connect.Response[v1.SetMetaDataResponse], error) {
	if m.setMetaData != nil {
		return m.setMetaData(ctx, req)
	}
	return connect.NewResponse(&v1.SetMetaDataResponse{}), nil
}

func (m *mockActionRunHandler) GetMetaData(ctx context.Context, req *connect.Request[v1.GetMetaDataRequest]) (*connect.Response[v1.GetMetaDataResponse], error) {
	if m.getMetaData != nil {
		return m.getMetaData(ctx, req)
	}
	return connect.NewResponse(&v1.GetMetaDataResponse{Value: "run-val"}), nil
}

func (m *mockActionRunHandler) CreateAnnotation(ctx context.Context, req *connect.Request[v1.CreateAnnotationRequest]) (*connect.Response[v1.CreateAnnotationResponse], error) {
	if m.createAnnotation != nil {
		return m.createAnnotation(ctx, req)
	}
	return connect.NewResponse(&v1.CreateAnnotationResponse{
		Annotation: &v1.Annotation{
			Id:       "ann-1",
			RunId:    req.Msg.GetRunId(),
			ActionId: req.Msg.GetActionId(),
			Style:    req.Msg.GetStyle(),
			Body:     req.Msg.GetBody(),
		},
	}), nil
}

type mockActionMetaHandler struct {
	enactrv1connect.UnimplementedMetadataServiceHandler
	getMetadata  func(context.Context, *connect.Request[v1.GetMetadataRequest]) (*connect.Response[v1.GetMetadataResponse], error)
	listMetadata func(context.Context, *connect.Request[v1.ListMetadataRequest]) (*connect.Response[v1.ListMetadataResponse], error)
}

func (m *mockActionMetaHandler) GetMetadata(ctx context.Context, req *connect.Request[v1.GetMetadataRequest]) (*connect.Response[v1.GetMetadataResponse], error) {
	if m.getMetadata != nil {
		return m.getMetadata(ctx, req)
	}
	return connect.NewResponse(&v1.GetMetadataResponse{
		Metadata: &v1.Metadata{FlowId: "flow-1", Scope: req.Msg.GetScope(), Key: req.Msg.GetKey(), Value: "meta-val"},
	}), nil
}

func (m *mockActionMetaHandler) ListMetadata(ctx context.Context, req *connect.Request[v1.ListMetadataRequest]) (*connect.Response[v1.ListMetadataResponse], error) {
	if m.listMetadata != nil {
		return m.listMetadata(ctx, req)
	}
	return connect.NewResponse(&v1.ListMetadataResponse{
		Metadata: []*v1.Metadata{{FlowId: "flow-1", Scope: req.Msg.GetScope(), Key: "k1", Value: "v1"}},
	}), nil
}

func TestActionContextWireLoopback(t *testing.T) {
	const actionTok = "eyJhbGciOiJFUzI1NiJ9.DIRECT_ACTION_TOKEN.sig"

	var authTokenCalls atomic.Int32
	var mu sync.Mutex
	seenHeaders := make(map[string]http.Header)

	actH := &mockActionCtxHandler{}
	runH := &mockActionRunHandler{}
	metaH := &mockActionMetaHandler{}

	mux := http.NewServeMux()
	mux.HandleFunc("/auth/token", func(w http.ResponseWriter, r *http.Request) {
		authTokenCalls.Add(1)
		http.Error(w, "actionctx must never call /auth/token", http.StatusInternalServerError)
	})
	mux.Handle(runtimev1connect.NewActionContextServiceHandler(actH))
	mux.Handle(enactrv1connect.NewRunServiceHandler(runH))
	mux.Handle(enactrv1connect.NewMetadataServiceHandler(metaH))

	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		seenHeaders[r.URL.Path] = r.Header.Clone()
		mu.Unlock()
		mux.ServeHTTP(w, r)
	}))
	t.Cleanup(srv.Close)

	clearActionEnv(t)
	t.Setenv("ENACTR_SERVER_URL", srv.URL)
	t.Setenv("ENACTR_ACTION_TOKEN", actionTok)
	t.Setenv("ENACTR_WORKSPACE", "acme-prod")
	t.Setenv("ENACTR_RUN_ID", "run-42")
	t.Setenv("ENACTR_ACTION_ID", "act-99")

	fastRetry := wire.RetryPolicy{MaxAttempts: 3, BaseDelay: 5 * time.Millisecond, MaxDelay: 20 * time.Millisecond}
	ac, err := FromEnv(withRetryPolicy(fastRetry))
	if err != nil {
		t.Fatalf("FromEnv: %v", err)
	}
	ctx := context.Background()

	// 1. UploadActions round-trip + verify headers (direct bearer, zero /auth/token, no enactr-workspace).
	var uploadedYAML string
	actH.uploadActions = func(_ context.Context, req *connect.Request[runtimev1.UploadActionsRequest]) (*connect.Response[runtimev1.UploadActionsResponse], error) {
		if req.Msg.GetRunId() != "run-42" || req.Msg.GetActionId() != "act-99" {
			return nil, connect.NewError(connect.CodeInvalidArgument, errors.New("bad run/action id"))
		}
		uploadedYAML = req.Msg.GetActionsYaml()
		return connect.NewResponse(&runtimev1.UploadActionsResponse{
			ActionsCreated:  1,
			InsertedActions: []*v1.Action{{Id: "ins-1", Key: "dyn-1", Label: "Dynamic"}},
		}), nil
	}
	res, err := ac.UploadActions(ctx, []flow.Action{flow.Command("Dynamic").Key("dyn-1").Run("echo hi")})
	if err != nil {
		t.Fatalf("UploadActions: %v", err)
	}
	if res.ActionsCreated != 1 || len(res.InsertedActions) != 1 || !strings.Contains(uploadedYAML, "dyn-1") {
		t.Fatalf("unexpected UploadActions result: %+v yaml=%q", res, uploadedYAML)
	}

	mu.Lock()
	uploadHdr := seenHeaders[runtimev1connect.ActionContextServiceUploadActionsProcedure].Clone()
	mu.Unlock()
	if got := uploadHdr.Get("Authorization"); got != "Bearer "+actionTok {
		t.Fatalf("Authorization = %q, want Bearer %s", got, actionTok)
	}
	if got := uploadHdr.Get("User-Agent"); got != wire.UserAgent {
		t.Fatalf("User-Agent = %q, want %q", got, wire.UserAgent)
	}
	if got := uploadHdr.Get("Connect-Protocol-Version"); got != "1" {
		t.Fatalf("Connect-Protocol-Version = %q, want 1", got)
	}
	if got := uploadHdr.Get(wire.WorkspaceHeader); got != "" {
		t.Fatalf("actionctx must not send enactr-workspace header, got %q", got)
	}
	if authTokenCalls.Load() != 0 {
		t.Fatalf("actionctx called /auth/token %d times, want 0", authTokenCalls.Load())
	}

	// 2. UploadActions mutation must NOT auto-retry on Unavailable.
	var uploadAttempts atomic.Int32
	actH.uploadActions = func(_ context.Context, _ *connect.Request[runtimev1.UploadActionsRequest]) (*connect.Response[runtimev1.UploadActionsResponse], error) {
		uploadAttempts.Add(1)
		return nil, connect.NewError(connect.CodeUnavailable, errors.New("busy"))
	}
	if _, err := ac.UploadActionsYAML(ctx, "actions:\n  - command: true\n"); !enactr.IsUnavailable(err) {
		t.Fatalf("UploadActionsYAML expected IsUnavailable, got %v", err)
	}
	if uploadAttempts.Load() != 1 {
		t.Fatalf("UploadActions mutation retried (%d attempts, want 1)", uploadAttempts.Load())
	}

	// 3. Flow metadata, Run metadata, and Annotations round-trips (including retry on GetFlowMetadata).
	metaSet, err := ac.SetFlowMetadata(ctx, "release.digest", "sha256:1234")
	if err != nil || metaSet.Value != "sha256:1234" {
		t.Fatalf("SetFlowMetadata = (%+v, %v)", metaSet, err)
	}

	var getMetaAttempts atomic.Int32
	var gotScopePtr *string
	metaH.getMetadata = func(_ context.Context, req *connect.Request[v1.GetMetadataRequest]) (*connect.Response[v1.GetMetadataResponse], error) {
		if getMetaAttempts.Add(1) == 1 {
			return nil, connect.NewError(connect.CodeUnavailable, errors.New("transient"))
		}
		gotScopePtr = req.Msg.Scope
		return connect.NewResponse(&v1.GetMetadataResponse{
			Metadata: &v1.Metadata{FlowId: "flow-1", Key: req.Msg.GetKey(), Value: "sha256:1234"},
		}), nil
	}
	metaGot, err := ac.GetFlowMetadata(ctx, "", "release.digest", enactr.GlobalScope())
	if err != nil || metaGot.Value != "sha256:1234" {
		t.Fatalf("GetFlowMetadata = (%+v, %v)", metaGot, err)
	}
	if getMetaAttempts.Load() != 2 {
		t.Fatalf("GetFlowMetadata expected 2 attempts after transient Unavailable, got %d", getMetaAttempts.Load())
	}
	if gotScopePtr == nil || *gotScopePtr != "" {
		t.Fatalf("GetFlowMetadata scope = %v, want pointer to empty string", gotScopePtr)
	}

	listGot, err := ac.ListFlowMetadata(ctx, "", nil)
	if err != nil || len(listGot) != 1 {
		t.Fatalf("ListFlowMetadata = (%+v, %v)", listGot, err)
	}

	if err := ac.SetRunMetadata(ctx, "step.status", "ok"); err != nil {
		t.Fatalf("SetRunMetadata: %v", err)
	}
	if val, err := ac.GetRunMetadata(ctx, "step.status"); err != nil || val != "run-val" {
		t.Fatalf("GetRunMetadata = (%q, %v)", val, err)
	}

	annAction, err := ac.Annotate(ctx, enactr.AnnotationInfo, "action note")
	if err != nil || annAction.ActionID != "act-99" || annAction.RunID != "run-42" {
		t.Fatalf("Annotate = (%+v, %v)", annAction, err)
	}
	annRun, err := ac.AnnotateRun(ctx, enactr.AnnotationWarning, "run note")
	if err != nil || annRun.ActionID != "" || annRun.RunID != "run-42" {
		t.Fatalf("AnnotateRun = (%+v, %v)", annRun, err)
	}

	// 4. Per-RPC default timeout enforced even when caller ctx has longer deadline.
	releaseSlow := make(chan struct{})
	t.Cleanup(func() { close(releaseSlow) })
	metaH.listMetadata = func(ctx context.Context, _ *connect.Request[v1.ListMetadataRequest]) (*connect.Response[v1.ListMetadataResponse], error) {
		select {
		case <-releaseSlow:
			return connect.NewResponse(&v1.ListMetadataResponse{}), nil
		case <-ctx.Done():
			if errors.Is(ctx.Err(), context.DeadlineExceeded) {
				return nil, connect.NewError(connect.CodeDeadlineExceeded, ctx.Err())
			}
			return nil, connect.NewError(connect.CodeCanceled, ctx.Err())
		}
	}
	acShort, err := FromEnv(WithTimeout(70*time.Millisecond), withRetryPolicy(wire.RetryPolicy{MaxAttempts: 1}))
	if err != nil {
		t.Fatalf("FromEnv short timeout: %v", err)
	}
	longCtx, cancel := context.WithTimeout(ctx, 5*time.Second)
	defer cancel()
	start := time.Now()
	_, err = acShort.ListFlowMetadata(longCtx, "", nil)
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("expected context.DeadlineExceeded, got %v", err)
	}
	if time.Since(start) > 500*time.Millisecond {
		t.Fatalf("actionctx per-RPC timeout was skipped (elapsed %v)", time.Since(start))
	}
	if authTokenCalls.Load() != 0 {
		t.Fatalf("actionctx unexpectedly called /auth/token %d times", authTokenCalls.Load())
	}
}
