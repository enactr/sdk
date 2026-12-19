package enactr

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"math"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"connectrpc.com/connect"
	"google.golang.org/protobuf/types/known/timestamppb"

	"github.com/enactr/sdk-go/flow"
	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
	"github.com/enactr/sdk-go/internal/wire"
)

// loopbackHarness hosts a real httptest.Server backed by generated Connect
// handlers plus raw /auth/token and optional per-path fault injection.
type loopbackHarness struct {
	server *httptest.Server

	authCalls atomic.Int64
	mu        sync.Mutex

	expectedAPIToken string
	authHandler      func(w http.ResponseWriter, r *http.Request)
	rawOverride      func(w http.ResponseWriter, r *http.Request) bool

	lastHeaders map[string]http.Header

	flowHandler     *mockFlowHandler
	runHandler      *mockRunHandler
	metadataHandler *mockMetadataHandler
	secretHandler   *mockSecretHandler
	variableHandler *mockVariableHandler
}

func newLoopbackHarness(t *testing.T, apiToken string) *loopbackHarness {
	t.Helper()
	h := &loopbackHarness{
		expectedAPIToken: apiToken,
		lastHeaders:      make(map[string]http.Header),
		flowHandler:      &mockFlowHandler{},
		runHandler:       &mockRunHandler{},
		metadataHandler:  &mockMetadataHandler{},
		secretHandler:    &mockSecretHandler{},
		variableHandler:  &mockVariableHandler{},
	}

	mux := http.NewServeMux()
	mux.HandleFunc("/auth/token", func(w http.ResponseWriter, r *http.Request) {
		h.authCalls.Add(1)
		h.mu.Lock()
		fn := h.authHandler
		h.mu.Unlock()
		if fn != nil {
			fn(w, r)
			return
		}
		if r.Method != http.MethodPost {
			http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
			return
		}
		var req tokenExchangeReq
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			http.Error(w, "bad json", http.StatusBadRequest)
			return
		}
		if req.Token != h.expectedAPIToken {
			http.Error(w, "unauthorized", http.StatusUnauthorized)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(tokenExchangeResp{
			AccessToken: "jwt-default-1",
			ExpiresIn:   900,
		})
	})

	mount := func(path string, handler http.Handler) {
		mux.Handle(path, handler)
	}
	mount(enactrv1connect.NewFlowServiceHandler(h.flowHandler))
	mount(enactrv1connect.NewRunServiceHandler(h.runHandler))
	mount(enactrv1connect.NewMetadataServiceHandler(h.metadataHandler))
	mount(enactrv1connect.NewSecretServiceHandler(h.secretHandler))
	mount(enactrv1connect.NewVariableServiceHandler(h.variableHandler))

	h.server = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h.mu.Lock()
		h.lastHeaders[r.URL.Path] = r.Header.Clone()
		override := h.rawOverride
		h.mu.Unlock()
		if override != nil && override(w, r) {
			return
		}
		mux.ServeHTTP(w, r)
	}))
	t.Cleanup(h.server.Close)
	return h
}

func (h *loopbackHarness) headerFor(path string) http.Header {
	h.mu.Lock()
	defer h.mu.Unlock()
	return h.lastHeaders[path].Clone()
}

type mockFlowHandler struct {
	enactrv1connect.UnimplementedFlowServiceHandler
	getFlow       func(context.Context, *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error)
	listFlows     func(context.Context, *connect.Request[v1.ListFlowsRequest]) (*connect.Response[v1.ListFlowsResponse], error)
	putFlow       func(context.Context, *connect.Request[v1.PutFlowRequest]) (*connect.Response[v1.PutFlowResponse], error)
	getFlowSource func(context.Context, *connect.Request[v1.GetFlowSourceRequest]) (*connect.Response[v1.GetFlowSourceResponse], error)
	deleteFlow    func(context.Context, *connect.Request[v1.DeleteFlowRequest]) (*connect.Response[v1.DeleteFlowResponse], error)
	disableFlow   func(context.Context, *connect.Request[v1.DisableFlowRequest]) (*connect.Response[v1.DisableFlowResponse], error)
	enableFlow    func(context.Context, *connect.Request[v1.EnableFlowRequest]) (*connect.Response[v1.EnableFlowResponse], error)
}

func (m *mockFlowHandler) GetFlow(ctx context.Context, req *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
	if m.getFlow != nil {
		return m.getFlow(ctx, req)
	}
	return connect.NewResponse(&v1.GetFlowResponse{
		Flow: &v1.Flow{Id: "flow-1", FlowRef: req.Msg.GetFlowRef(), DisplayName: "Demo", State: "active"},
	}), nil
}

func (m *mockFlowHandler) ListFlows(ctx context.Context, req *connect.Request[v1.ListFlowsRequest]) (*connect.Response[v1.ListFlowsResponse], error) {
	if m.listFlows != nil {
		return m.listFlows(ctx, req)
	}
	return connect.NewResponse(&v1.ListFlowsResponse{}), nil
}

func (m *mockFlowHandler) PutFlow(ctx context.Context, req *connect.Request[v1.PutFlowRequest]) (*connect.Response[v1.PutFlowResponse], error) {
	if m.putFlow != nil {
		return m.putFlow(ctx, req)
	}
	return connect.NewResponse(&v1.PutFlowResponse{
		Flow: &v1.Flow{Id: "flow-put", FlowRef: req.Msg.GetFlowRef()},
		Sha:  "sha-put",
	}), nil
}

func (m *mockFlowHandler) GetFlowSource(ctx context.Context, req *connect.Request[v1.GetFlowSourceRequest]) (*connect.Response[v1.GetFlowSourceResponse], error) {
	if m.getFlowSource != nil {
		return m.getFlowSource(ctx, req)
	}
	return connect.NewResponse(&v1.GetFlowSourceResponse{Content: "actions:\n  - command: true\n", Sha: "sha-src"}), nil
}

func (m *mockFlowHandler) DeleteFlow(ctx context.Context, req *connect.Request[v1.DeleteFlowRequest]) (*connect.Response[v1.DeleteFlowResponse], error) {
	if m.deleteFlow != nil {
		return m.deleteFlow(ctx, req)
	}
	return connect.NewResponse(&v1.DeleteFlowResponse{}), nil
}

func (m *mockFlowHandler) DisableFlow(ctx context.Context, req *connect.Request[v1.DisableFlowRequest]) (*connect.Response[v1.DisableFlowResponse], error) {
	if m.disableFlow != nil {
		return m.disableFlow(ctx, req)
	}
	return connect.NewResponse(&v1.DisableFlowResponse{
		Flow: &v1.Flow{Id: "flow-1", FlowRef: req.Msg.GetFlowRef(), State: "disabled"},
	}), nil
}

func (m *mockFlowHandler) EnableFlow(ctx context.Context, req *connect.Request[v1.EnableFlowRequest]) (*connect.Response[v1.EnableFlowResponse], error) {
	if m.enableFlow != nil {
		return m.enableFlow(ctx, req)
	}
	return connect.NewResponse(&v1.EnableFlowResponse{
		Flow: &v1.Flow{Id: "flow-1", FlowRef: req.Msg.GetFlowRef(), State: "active"},
	}), nil
}

type mockRunHandler struct {
	enactrv1connect.UnimplementedRunServiceHandler
	createRun         func(context.Context, *connect.Request[v1.CreateRunRequest]) (*connect.Response[v1.CreateRunResponse], error)
	getDispatchInputs func(context.Context, *connect.Request[v1.GetDispatchInputsRequest]) (*connect.Response[v1.GetDispatchInputsResponse], error)
	getRun            func(context.Context, *connect.Request[v1.GetRunRequest]) (*connect.Response[v1.GetRunResponse], error)
	listRuns          func(context.Context, *connect.Request[v1.ListRunsRequest]) (*connect.Response[v1.ListRunsResponse], error)
	cancelRun         func(context.Context, *connect.Request[v1.CancelRunRequest]) (*connect.Response[v1.CancelRunResponse], error)
	retryRun          func(context.Context, *connect.Request[v1.RetryRunRequest]) (*connect.Response[v1.RetryRunResponse], error)
	approveRun        func(context.Context, *connect.Request[v1.ApproveRunRequest]) (*connect.Response[v1.ApproveRunResponse], error)
	unblockAction     func(context.Context, *connect.Request[v1.UnblockActionRequest]) (*connect.Response[v1.UnblockActionResponse], error)
	setMetaData       func(context.Context, *connect.Request[v1.SetMetaDataRequest]) (*connect.Response[v1.SetMetaDataResponse], error)
	getMetaData       func(context.Context, *connect.Request[v1.GetMetaDataRequest]) (*connect.Response[v1.GetMetaDataResponse], error)
	createAnnotation  func(context.Context, *connect.Request[v1.CreateAnnotationRequest]) (*connect.Response[v1.CreateAnnotationResponse], error)
}

func (m *mockRunHandler) CreateRun(ctx context.Context, req *connect.Request[v1.CreateRunRequest]) (*connect.Response[v1.CreateRunResponse], error) {
	if m.createRun != nil {
		return m.createRun(ctx, req)
	}
	return connect.NewResponse(&v1.CreateRunResponse{
		Run: &v1.Run{Id: "run-1", Number: 1, State: "queued", Ref: req.Msg.GetRef(), Inputs: req.Msg.GetInputs()},
	}), nil
}

func (m *mockRunHandler) GetDispatchInputs(ctx context.Context, req *connect.Request[v1.GetDispatchInputsRequest]) (*connect.Response[v1.GetDispatchInputsResponse], error) {
	if m.getDispatchInputs != nil {
		return m.getDispatchInputs(ctx, req)
	}
	return connect.NewResponse(&v1.GetDispatchInputsResponse{
		Ref:     req.Msg.GetRef(),
		RefType: "branch",
		Sha:     "deadbeef",
		Inputs:  []*v1.DispatchInput{{Name: "env", Type: "choice", Options: []string{"staging", "prod"}}},
	}), nil
}

func (m *mockRunHandler) GetRun(ctx context.Context, req *connect.Request[v1.GetRunRequest]) (*connect.Response[v1.GetRunResponse], error) {
	if m.getRun != nil {
		return m.getRun(ctx, req)
	}
	return connect.NewResponse(&v1.GetRunResponse{
		Run: &v1.Run{Id: "run-1", Number: req.Msg.GetRunNumber(), State: "succeeded", IsTerminal: true},
	}), nil
}

func (m *mockRunHandler) ListRuns(ctx context.Context, req *connect.Request[v1.ListRunsRequest]) (*connect.Response[v1.ListRunsResponse], error) {
	if m.listRuns != nil {
		return m.listRuns(ctx, req)
	}
	return connect.NewResponse(&v1.ListRunsResponse{}), nil
}

func (m *mockRunHandler) CancelRun(ctx context.Context, req *connect.Request[v1.CancelRunRequest]) (*connect.Response[v1.CancelRunResponse], error) {
	if m.cancelRun != nil {
		return m.cancelRun(ctx, req)
	}
	return connect.NewResponse(&v1.CancelRunResponse{Run: &v1.Run{Id: "run-1", Number: req.Msg.GetRunNumber(), State: "canceled", IsTerminal: true}}), nil
}

func (m *mockRunHandler) RetryRun(ctx context.Context, req *connect.Request[v1.RetryRunRequest]) (*connect.Response[v1.RetryRunResponse], error) {
	if m.retryRun != nil {
		return m.retryRun(ctx, req)
	}
	return connect.NewResponse(&v1.RetryRunResponse{Run: &v1.Run{Id: "run-1", Number: req.Msg.GetRunNumber(), Attempt: 2, State: "queued"}}), nil
}

func (m *mockRunHandler) ApproveRun(ctx context.Context, req *connect.Request[v1.ApproveRunRequest]) (*connect.Response[v1.ApproveRunResponse], error) {
	if m.approveRun != nil {
		return m.approveRun(ctx, req)
	}
	return connect.NewResponse(&v1.ApproveRunResponse{Run: &v1.Run{Id: "run-1", State: "running", Trusted: true}}), nil
}

func (m *mockRunHandler) UnblockAction(ctx context.Context, req *connect.Request[v1.UnblockActionRequest]) (*connect.Response[v1.UnblockActionResponse], error) {
	if m.unblockAction != nil {
		return m.unblockAction(ctx, req)
	}
	return connect.NewResponse(&v1.UnblockActionResponse{Action: &v1.Action{Id: req.Msg.GetActionId(), State: "passed", IsTerminal: true}}), nil
}

func (m *mockRunHandler) SetMetaData(ctx context.Context, req *connect.Request[v1.SetMetaDataRequest]) (*connect.Response[v1.SetMetaDataResponse], error) {
	if m.setMetaData != nil {
		return m.setMetaData(ctx, req)
	}
	return connect.NewResponse(&v1.SetMetaDataResponse{}), nil
}

func (m *mockRunHandler) GetMetaData(ctx context.Context, req *connect.Request[v1.GetMetaDataRequest]) (*connect.Response[v1.GetMetaDataResponse], error) {
	if m.getMetaData != nil {
		return m.getMetaData(ctx, req)
	}
	return connect.NewResponse(&v1.GetMetaDataResponse{Value: "val-for-" + req.Msg.GetKey()}), nil
}

func (m *mockRunHandler) CreateAnnotation(ctx context.Context, req *connect.Request[v1.CreateAnnotationRequest]) (*connect.Response[v1.CreateAnnotationResponse], error) {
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

type mockMetadataHandler struct {
	enactrv1connect.UnimplementedMetadataServiceHandler
	getMetadata    func(context.Context, *connect.Request[v1.GetMetadataRequest]) (*connect.Response[v1.GetMetadataResponse], error)
	listMetadata   func(context.Context, *connect.Request[v1.ListMetadataRequest]) (*connect.Response[v1.ListMetadataResponse], error)
	deleteMetadata func(context.Context, *connect.Request[v1.DeleteMetadataRequest]) (*connect.Response[v1.DeleteMetadataResponse], error)
}

func (m *mockMetadataHandler) GetMetadata(ctx context.Context, req *connect.Request[v1.GetMetadataRequest]) (*connect.Response[v1.GetMetadataResponse], error) {
	if m.getMetadata != nil {
		return m.getMetadata(ctx, req)
	}
	return connect.NewResponse(&v1.GetMetadataResponse{
		Metadata: &v1.Metadata{FlowId: "flow-1", Key: req.Msg.GetKey(), Scope: req.Msg.GetScope(), Value: "v1"},
	}), nil
}

func (m *mockMetadataHandler) ListMetadata(ctx context.Context, req *connect.Request[v1.ListMetadataRequest]) (*connect.Response[v1.ListMetadataResponse], error) {
	if m.listMetadata != nil {
		return m.listMetadata(ctx, req)
	}
	return connect.NewResponse(&v1.ListMetadataResponse{}), nil
}

func (m *mockMetadataHandler) DeleteMetadata(ctx context.Context, req *connect.Request[v1.DeleteMetadataRequest]) (*connect.Response[v1.DeleteMetadataResponse], error) {
	if m.deleteMetadata != nil {
		return m.deleteMetadata(ctx, req)
	}
	return connect.NewResponse(&v1.DeleteMetadataResponse{}), nil
}

type mockSecretHandler struct {
	enactrv1connect.UnimplementedSecretServiceHandler
	putSecret        func(context.Context, *connect.Request[v1.PutSecretRequest]) (*connect.Response[v1.PutSecretResponse], error)
	listSecrets      func(context.Context, *connect.Request[v1.ListSecretsRequest]) (*connect.Response[v1.ListSecretsResponse], error)
	deleteSecret     func(context.Context, *connect.Request[v1.DeleteSecretRequest]) (*connect.Response[v1.DeleteSecretResponse], error)
	listSecretEvents func(context.Context, *connect.Request[v1.ListSecretEventsRequest]) (*connect.Response[v1.ListSecretEventsResponse], error)
}

func (m *mockSecretHandler) PutSecret(ctx context.Context, req *connect.Request[v1.PutSecretRequest]) (*connect.Response[v1.PutSecretResponse], error) {
	if m.putSecret != nil {
		return m.putSecret(ctx, req)
	}
	return connect.NewResponse(&v1.PutSecretResponse{
		Secret: &v1.WorkspaceSecret{Id: "sec-1", Name: req.Msg.GetName(), WorkspaceId: "ws-1"},
	}), nil
}

func (m *mockSecretHandler) ListSecrets(ctx context.Context, req *connect.Request[v1.ListSecretsRequest]) (*connect.Response[v1.ListSecretsResponse], error) {
	if m.listSecrets != nil {
		return m.listSecrets(ctx, req)
	}
	return connect.NewResponse(&v1.ListSecretsResponse{
		Secrets: []*v1.WorkspaceSecret{{Id: "sec-1", Name: "DB_PASS", WorkspaceId: "ws-1"}},
	}), nil
}

func (m *mockSecretHandler) DeleteSecret(ctx context.Context, req *connect.Request[v1.DeleteSecretRequest]) (*connect.Response[v1.DeleteSecretResponse], error) {
	if m.deleteSecret != nil {
		return m.deleteSecret(ctx, req)
	}
	return connect.NewResponse(&v1.DeleteSecretResponse{}), nil
}

func (m *mockSecretHandler) ListSecretEvents(ctx context.Context, req *connect.Request[v1.ListSecretEventsRequest]) (*connect.Response[v1.ListSecretEventsResponse], error) {
	if m.listSecretEvents != nil {
		return m.listSecretEvents(ctx, req)
	}
	return connect.NewResponse(&v1.ListSecretEventsResponse{}), nil
}

type mockVariableHandler struct {
	enactrv1connect.UnimplementedVariableServiceHandler
	putVariable    func(context.Context, *connect.Request[v1.PutVariableRequest]) (*connect.Response[v1.PutVariableResponse], error)
	getVariable    func(context.Context, *connect.Request[v1.GetVariableRequest]) (*connect.Response[v1.GetVariableResponse], error)
	listVariables  func(context.Context, *connect.Request[v1.ListVariablesRequest]) (*connect.Response[v1.ListVariablesResponse], error)
	deleteVariable func(context.Context, *connect.Request[v1.DeleteVariableRequest]) (*connect.Response[v1.DeleteVariableResponse], error)
}

func (m *mockVariableHandler) PutVariable(ctx context.Context, req *connect.Request[v1.PutVariableRequest]) (*connect.Response[v1.PutVariableResponse], error) {
	if m.putVariable != nil {
		return m.putVariable(ctx, req)
	}
	return connect.NewResponse(&v1.PutVariableResponse{
		Variable: &v1.WorkspaceVariable{Id: "var-1", Name: req.Msg.GetName(), Value: req.Msg.GetValue()},
	}), nil
}

func (m *mockVariableHandler) GetVariable(ctx context.Context, req *connect.Request[v1.GetVariableRequest]) (*connect.Response[v1.GetVariableResponse], error) {
	if m.getVariable != nil {
		return m.getVariable(ctx, req)
	}
	return connect.NewResponse(&v1.GetVariableResponse{
		Variable: &v1.WorkspaceVariable{Id: "var-1", Name: req.Msg.GetName(), Value: "us-east-1"},
	}), nil
}

func (m *mockVariableHandler) ListVariables(ctx context.Context, req *connect.Request[v1.ListVariablesRequest]) (*connect.Response[v1.ListVariablesResponse], error) {
	if m.listVariables != nil {
		return m.listVariables(ctx, req)
	}
	return connect.NewResponse(&v1.ListVariablesResponse{
		Variables: []*v1.WorkspaceVariable{{Id: "var-1", Name: "REGION", Value: "us-east-1"}},
	}), nil
}

func (m *mockVariableHandler) DeleteVariable(ctx context.Context, req *connect.Request[v1.DeleteVariableRequest]) (*connect.Response[v1.DeleteVariableResponse], error) {
	if m.deleteVariable != nil {
		return m.deleteVariable(ctx, req)
	}
	return connect.NewResponse(&v1.DeleteVariableResponse{}), nil
}

func TestWireAuthAndSingleflight(t *testing.T) {
	const apiToken = "en_api_loopback_secret_token"

	t.Run("25 concurrent Flows.Get trigger exactly 1 POST /auth/token", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var capturedToken string
		var authMu sync.Mutex
		h.authHandler = func(w http.ResponseWriter, r *http.Request) {
			var req tokenExchangeReq
			if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
				http.Error(w, "bad body", http.StatusBadRequest)
				return
			}
			authMu.Lock()
			capturedToken = req.Token
			authMu.Unlock()
			time.Sleep(25 * time.Millisecond) // let all 25 callers coalesce
			w.Header().Set("Content-Type", "application/json")
			_ = json.NewEncoder(w).Encode(tokenExchangeResp{AccessToken: "jwt-singleflight-1", ExpiresIn: 900})
		}

		c, err := New(context.Background(),
			WithServerURL(h.server.URL),
			WithAPIToken(apiToken),
		)
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		const workers = 25
		var wg sync.WaitGroup
		errs := make(chan error, workers)
		for range workers {
			wg.Add(1)
			go func() {
				defer wg.Done()
				info, err := c.Flows.Get(context.Background(), "enactr://svc/payments")
				if err != nil {
					errs <- err
					return
				}
				if info.FlowRef != "enactr://svc/payments" {
					errs <- fmt.Errorf("unexpected FlowRef: %q", info.FlowRef)
				}
			}()
		}
		wg.Wait()
		close(errs)
		for err := range errs {
			t.Fatalf("concurrent Flows.Get failed: %v", err)
		}
		if got := h.authCalls.Load(); got != 1 {
			t.Fatalf("POST /auth/token count = %d, want 1", got)
		}
		if capturedToken != apiToken {
			t.Fatalf("token exchange sent %q, want %q", capturedToken, apiToken)
		}
	})

	t.Run("proactive refresh at T-120s and safe expires_in handling", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var callSeq atomic.Int32
		h.authHandler = func(w http.ResponseWriter, r *http.Request) {
			n := callSeq.Add(1)
			w.Header().Set("Content-Type", "application/json")
			var exp uint64
			switch n {
			case 1:
				exp = 0 // defaults to 900s (refreshAt = +780s)
			case 2:
				exp = math.MaxUint64 // must not overflow int64 duration
			default:
				exp = 900
			}
			_ = json.NewEncoder(w).Encode(tokenExchangeResp{
				AccessToken: fmt.Sprintf("jwt-gen-%d", n),
				ExpiresIn:   exp,
			})
		}

		var observedAuth []string
		var obsMu sync.Mutex
		h.flowHandler.getFlow = func(_ context.Context, req *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
			obsMu.Lock()
			observedAuth = append(observedAuth, req.Header().Get("Authorization"))
			obsMu.Unlock()
			return connect.NewResponse(&v1.GetFlowResponse{Flow: &v1.Flow{FlowRef: req.Msg.GetFlowRef()}}), nil
		}

		c, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		var clockMu sync.Mutex
		now := time.Date(2026, 6, 1, 12, 0, 0, 0, time.UTC)
		c.tokens.now = func() time.Time {
			clockMu.Lock()
			defer clockMu.Unlock()
			return now
		}

		// Initial exchange (expires_in=0 -> default 900s -> refresh at +780s).
		if _, err := c.Flows.Get(context.Background(), "enactr://svc/a"); err != nil {
			t.Fatalf("call 1: %v", err)
		}
		// Advance to +779s: still cached.
		clockMu.Lock()
		now = now.Add(779 * time.Second)
		clockMu.Unlock()
		if _, err := c.Flows.Get(context.Background(), "enactr://svc/a"); err != nil {
			t.Fatalf("call 2: %v", err)
		}
		if h.authCalls.Load() != 1 {
			t.Fatalf("expected cached token before T-120s, authCalls=%d", h.authCalls.Load())
		}

		// Advance past T-120s (+781s): triggers proactive refresh (returns MaxUint64 TTL).
		clockMu.Lock()
		now = now.Add(2 * time.Second)
		clockMu.Unlock()
		if _, err := c.Flows.Get(context.Background(), "enactr://svc/a"); err != nil {
			t.Fatalf("call 3: %v", err)
		}
		if h.authCalls.Load() != 2 {
			t.Fatalf("expected proactive refresh at T-120s, authCalls=%d", h.authCalls.Load())
		}
		// Subsequent call with MaxUint64 TTL stays cached (proving no negative int64 overflow!).
		if _, err := c.Flows.Get(context.Background(), "enactr://svc/a"); err != nil {
			t.Fatalf("call 4: %v", err)
		}
		if h.authCalls.Load() != 2 {
			t.Fatalf("MaxUint64 expires_in overflowed refreshAt, authCalls=%d", h.authCalls.Load())
		}

		wantAuth := []string{"Bearer jwt-gen-1", "Bearer jwt-gen-1", "Bearer jwt-gen-2", "Bearer jwt-gen-2"}
		if strings.Join(observedAuth, ",") != strings.Join(wantAuth, ",") {
			t.Fatalf("observed Authorization headers = %v, want %v", observedAuth, wantAuth)
		}
	})

	t.Run("reactive unauthenticated refreshes once and replays", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var authSeq atomic.Int32
		h.authHandler = func(w http.ResponseWriter, r *http.Request) {
			n := authSeq.Add(1)
			w.Header().Set("Content-Type", "application/json")
			_ = json.NewEncoder(w).Encode(tokenExchangeResp{
				AccessToken: fmt.Sprintf("jwt-reactive-%d", n),
				ExpiresIn:   900,
			})
		}

		var rpcCalls atomic.Int32
		h.flowHandler.getFlow = func(_ context.Context, req *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
			rpcCalls.Add(1)
			if req.Header().Get("Authorization") == "Bearer jwt-reactive-1" {
				return nil, connect.NewError(connect.CodeUnauthenticated, errors.New("token revoked"))
			}
			return connect.NewResponse(&v1.GetFlowResponse{Flow: &v1.Flow{FlowRef: req.Msg.GetFlowRef()}}), nil
		}

		c, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
		if err != nil {
			t.Fatalf("New: %v", err)
		}
		info, err := c.Flows.Get(context.Background(), "enactr://svc/a")
		if err != nil {
			t.Fatalf("expected reactive refresh + replay to succeed, got %v", err)
		}
		if info.FlowRef != "enactr://svc/a" {
			t.Fatalf("unexpected FlowRef: %q", info.FlowRef)
		}
		if h.authCalls.Load() != 2 || rpcCalls.Load() != 2 {
			t.Fatalf("authCalls=%d rpcCalls=%d, want 2 and 2", h.authCalls.Load(), rpcCalls.Load())
		}
	})

	t.Run("401 and 403 from /auth/token fail immediately with zero retries", func(t *testing.T) {
		for _, tc := range []struct {
			name   string
			status int
			check  func(error) bool
		}{
			{"401 unauthorized", http.StatusUnauthorized, IsUnauthenticated},
			{"403 forbidden", http.StatusForbidden, IsPermissionDenied},
		} {
			t.Run(tc.name, func(t *testing.T) {
				h := newLoopbackHarness(t, apiToken)
				h.authHandler = func(w http.ResponseWriter, r *http.Request) {
					http.Error(w, "denied", tc.status)
				}
				c, err := New(context.Background(),
					WithServerURL(h.server.URL),
					WithAPIToken(apiToken),
					withRetryPolicy(wire.RetryPolicy{MaxAttempts: 3, BaseDelay: 5 * time.Millisecond, MaxDelay: 20 * time.Millisecond}),
				)
				if err != nil {
					t.Fatalf("New: %v", err)
				}
				_, err = c.Flows.Get(context.Background(), "enactr://svc/a")
				if !tc.check(err) {
					t.Fatalf("status %d: unexpected error %v", tc.status, err)
				}
				if got := h.authCalls.Load(); got != 1 {
					t.Fatalf("status %d: expected 1 /auth/token call (zero retry loop), got %d", tc.status, got)
				}
			})
		}
	})

	t.Run("singleflight leader honors caller ctx cancellation immediately on stalled /auth/token", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		releaseAuth := make(chan struct{})
		t.Cleanup(func() { close(releaseAuth) })

		h.authHandler = func(w http.ResponseWriter, r *http.Request) {
			select {
			case <-releaseAuth:
			case <-r.Context().Done():
				return
			}
			w.Header().Set("Content-Type", "application/json")
			_ = json.NewEncoder(w).Encode(tokenExchangeResp{AccessToken: "jwt-late", ExpiresIn: 900})
		}

		c, err := New(context.Background(),
			WithServerURL(h.server.URL),
			WithAPIToken(apiToken),
			WithTimeout(5*time.Second),
		)
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		ctx, cancel := context.WithTimeout(context.Background(), 50*time.Millisecond)
		defer cancel()

		start := time.Now()
		_, err = c.Flows.Get(ctx, "enactr://svc/a")
		elapsed := time.Since(start)
		if !errors.Is(err, context.DeadlineExceeded) {
			t.Fatalf("expected context.DeadlineExceeded, got %v", err)
		}
		if elapsed > 500*time.Millisecond {
			t.Fatalf("leader blocked too long after caller ctx deadline: %v", elapsed)
		}
	})

	t.Run("per-RPC default timeout enforced even when caller ctx has longer deadline", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		releaseRPC := make(chan struct{})
		t.Cleanup(func() { close(releaseRPC) })

		h.flowHandler.getFlow = func(ctx context.Context, _ *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
			select {
			case <-releaseRPC:
				return connect.NewResponse(&v1.GetFlowResponse{}), nil
			case <-ctx.Done():
				if errors.Is(ctx.Err(), context.DeadlineExceeded) {
					return nil, connect.NewError(connect.CodeDeadlineExceeded, ctx.Err())
				}
				return nil, connect.NewError(connect.CodeCanceled, ctx.Err())
			}
		}

		c, err := New(context.Background(),
			WithServerURL(h.server.URL),
			WithAPIToken(apiToken),
			WithTimeout(80*time.Millisecond),
			withRetryPolicy(wire.RetryPolicy{MaxAttempts: 1}),
		)
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		// Warm token cache first so auth doesn't eat into RPC timeout measurement.
		if _, _, err := c.tokens.get(context.Background()); err != nil {
			t.Fatalf("warm token: %v", err)
		}

		// Caller sets a much longer 5s deadline (like Runs.Wait); per-RPC 80ms timeout must still fire.
		longCtx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
		defer cancel()

		start := time.Now()
		_, err = c.Flows.Get(longCtx, "enactr://svc/slow")
		elapsed := time.Since(start)
		if !errors.Is(err, context.DeadlineExceeded) && !IsUnavailable(err) {
			t.Fatalf("expected context.DeadlineExceeded or CodeUnavailable, got %v", err)
		}
		if elapsed > 500*time.Millisecond {
			t.Fatalf("per-RPC timeout was skipped (elapsed %v)", elapsed)
		}
	})
}

func TestWireHeadersAndWorkspaceGuard(t *testing.T) {
	const apiToken = "en_api_headers_test"
	h := newLoopbackHarness(t, apiToken)

	cNoWS, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
	if err != nil {
		t.Fatalf("New: %v", err)
	}
	if _, err := cNoWS.Flows.Get(context.Background(), "enactr://svc/a"); err != nil {
		t.Fatalf("Flows.Get without workspace: %v", err)
	}

	hdr := h.headerFor(enactrv1connect.FlowServiceGetFlowProcedure)
	if got := hdr.Get("Authorization"); got != "Bearer jwt-default-1" {
		t.Fatalf("Authorization = %q, want Bearer jwt-default-1", got)
	}
	if got := hdr.Get("Connect-Protocol-Version"); got != "1" {
		t.Fatalf("Connect-Protocol-Version = %q, want 1", got)
	}
	if got := hdr.Get("User-Agent"); got != wire.UserAgent {
		t.Fatalf("User-Agent = %q, want %q", got, wire.UserAgent)
	}
	if got := hdr.Get(wire.WorkspaceHeader); got != "" {
		t.Fatalf("enactr-workspace must be omitted when unset, got %q", got)
	}

	// Immutable clone with workspace shares token cache and sends enactr-workspace.
	cProd := cNoWS.WithWorkspace("acme-prod")
	if _, err := cProd.Flows.Get(context.Background(), "enactr://svc/a"); err != nil {
		t.Fatalf("Flows.Get with workspace: %v", err)
	}
	if got := h.headerFor(enactrv1connect.FlowServiceGetFlowProcedure).Get(wire.WorkspaceHeader); got != "acme-prod" {
		t.Fatalf("cloned enactr-workspace = %q, want acme-prod", got)
	}
	if h.authCalls.Load() != 1 {
		t.Fatalf("expected clone to share token cache (1 /auth/token), got %d", h.authCalls.Load())
	}

	// Original client remains untouched and still omits enactr-workspace.
	if _, err := cNoWS.Flows.Get(context.Background(), "enactr://svc/a"); err != nil {
		t.Fatalf("original Flows.Get: %v", err)
	}
	if got := h.headerFor(enactrv1connect.FlowServiceGetFlowProcedure).Get(wire.WorkspaceHeader); got != "" {
		t.Fatalf("original client mutated workspace header: %q", got)
	}
}

func TestWireIdempotentRetriesAndRetryAfter(t *testing.T) {
	const apiToken = "en_api_retry_test"
	fastRetry := wire.RetryPolicy{MaxAttempts: 3, BaseDelay: 5 * time.Millisecond, MaxDelay: 25 * time.Millisecond}

	t.Run("read-only Flows.Get retries raw HTTP 503, Connect Unavailable, and TCP hijack reset", func(t *testing.T) {
		cases := []struct {
			name string
			mode string
		}{
			{"raw HTTP 503", "http503"},
			{"Connect Unavailable", "unavailable"},
			{"TCP connection reset", "hijack"},
		}
		for _, tc := range cases {
			t.Run(tc.name, func(t *testing.T) {
				h := newLoopbackHarness(t, apiToken)
				var attempts atomic.Int32
				if tc.mode == "unavailable" {
					h.flowHandler.getFlow = func(_ context.Context, req *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
						if attempts.Add(1) <= 2 {
							return nil, connect.NewError(connect.CodeUnavailable, errors.New("backend busy"))
						}
						return connect.NewResponse(&v1.GetFlowResponse{Flow: &v1.Flow{FlowRef: req.Msg.GetFlowRef()}}), nil
					}
				} else {
					h.rawOverride = func(w http.ResponseWriter, r *http.Request) bool {
						if r.URL.Path != enactrv1connect.FlowServiceGetFlowProcedure {
							return false
						}
						if attempts.Add(1) <= 2 {
							if tc.mode == "http503" {
								w.Header().Set("Content-Type", "text/plain")
								w.WriteHeader(http.StatusServiceUnavailable)
								_, _ = w.Write([]byte("proxy 503"))
								return true
							}
							if hj, ok := w.(http.Hijacker); ok {
								conn, _, err := hj.Hijack()
								if err == nil {
									_ = conn.Close()
									return true
								}
							}
						}
						return false
					}
				}

				c, err := New(context.Background(),
					WithServerURL(h.server.URL),
					WithAPIToken(apiToken),
					withRetryPolicy(fastRetry),
				)
				if err != nil {
					t.Fatalf("New: %v", err)
				}
				info, err := c.Flows.Get(context.Background(), "enactr://svc/retry")
				if err != nil {
					t.Fatalf("%s: expected retry success, got %v", tc.name, err)
				}
				if info.FlowRef != "enactr://svc/retry" {
					t.Fatalf("unexpected FlowRef: %q", info.FlowRef)
				}
				if attempts.Load() != 3 {
					t.Fatalf("%s: attempts = %d, want 3", tc.name, attempts.Load())
				}
			})
		}
	})

	t.Run("proxy HTTP 429 Retry-After is captured and not truncated at MaxDelay", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var attempts atomic.Int32
		h.rawOverride = func(w http.ResponseWriter, r *http.Request) bool {
			if r.URL.Path != enactrv1connect.FlowServiceGetFlowProcedure {
				return false
			}
			if attempts.Add(1) == 1 {
				w.Header().Set("Content-Type", "text/plain")
				w.Header().Set("Retry-After", "1")
				w.WriteHeader(http.StatusTooManyRequests)
				_, _ = w.Write([]byte("rate limited by proxy"))
				return true
			}
			return false
		}

		c, err := New(context.Background(),
			WithServerURL(h.server.URL),
			WithAPIToken(apiToken),
			// MaxDelay is 25ms, far smaller than Retry-After: 1s.
			withRetryPolicy(fastRetry),
		)
		if err != nil {
			t.Fatalf("New: %v", err)
		}
		start := time.Now()
		if _, err := c.Flows.Get(context.Background(), "enactr://svc/rl"); err != nil {
			t.Fatalf("Flows.Get after HTTP 429 Retry-After failed: %v", err)
		}
		elapsed := time.Since(start)
		if elapsed < 900*time.Millisecond {
			t.Fatalf("Retry-After: 1 was truncated or ignored (elapsed %v)", elapsed)
		}
		if attempts.Load() != 2 {
			t.Fatalf("attempts = %d, want 2", attempts.Load())
		}
	})

	t.Run("Connect ResourceExhausted retries only when Retry-After is present", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var attempts atomic.Int32
		h.flowHandler.getFlow = func(_ context.Context, _ *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
			attempts.Add(1)
			return nil, connect.NewError(connect.CodeResourceExhausted, errors.New("hard quota exceeded"))
		}

		c, err := New(context.Background(),
			WithServerURL(h.server.URL),
			WithAPIToken(apiToken),
			withRetryPolicy(fastRetry),
		)
		if err != nil {
			t.Fatalf("New: %v", err)
		}
		_, err = c.Flows.Get(context.Background(), "enactr://svc/quota")
		if !IsResourceExhausted(err) {
			t.Fatalf("expected IsResourceExhausted, got %v", err)
		}
		if attempts.Load() != 1 {
			t.Fatalf("ResourceExhausted without Retry-After should not retry; attempts=%d", attempts.Load())
		}

		// Now return ResourceExhausted WITH Retry-After: 1 on attempt 1 -> retries and succeeds.
		attempts.Store(0)
		h.flowHandler.getFlow = func(_ context.Context, req *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
			if attempts.Add(1) == 1 {
				cErr := connect.NewError(connect.CodeResourceExhausted, errors.New("rate limit"))
				cErr.Meta().Set("Retry-After", "1")
				return nil, cErr
			}
			return connect.NewResponse(&v1.GetFlowResponse{Flow: &v1.Flow{FlowRef: req.Msg.GetFlowRef()}}), nil
		}
		start := time.Now()
		if _, err := c.Flows.Get(context.Background(), "enactr://svc/quota-rl"); err != nil {
			t.Fatalf("ResourceExhausted with Retry-After should retry and succeed, got %v", err)
		}
		if attempts.Load() != 2 {
			t.Fatalf("ResourceExhausted with Retry-After attempts = %d, want 2", attempts.Load())
		}
		if time.Since(start) < 900*time.Millisecond {
			t.Fatalf("ResourceExhausted Retry-After: 1 was not honored (elapsed %v)", time.Since(start))
		}
	})

	t.Run("mutations never auto-retry on HTTP 503 or Connect Unavailable", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var runCreateCalls, secretPutCalls, unblockCalls atomic.Int32

		h.runHandler.createRun = func(_ context.Context, _ *connect.Request[v1.CreateRunRequest]) (*connect.Response[v1.CreateRunResponse], error) {
			runCreateCalls.Add(1)
			return nil, connect.NewError(connect.CodeUnavailable, errors.New("unavailable"))
		}
		h.rawOverride = func(w http.ResponseWriter, r *http.Request) bool {
			if r.URL.Path == enactrv1connect.SecretServicePutSecretProcedure {
				secretPutCalls.Add(1)
				w.WriteHeader(http.StatusServiceUnavailable)
				return true
			}
			return false
		}
		h.runHandler.unblockAction = func(_ context.Context, _ *connect.Request[v1.UnblockActionRequest]) (*connect.Response[v1.UnblockActionResponse], error) {
			unblockCalls.Add(1)
			return nil, connect.NewError(connect.CodeUnavailable, errors.New("unavailable"))
		}

		c, err := New(context.Background(),
			WithServerURL(h.server.URL),
			WithAPIToken(apiToken),
			withRetryPolicy(fastRetry),
		)
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		if _, err := c.Runs.Create(context.Background(), CreateRunInput{FlowRef: "enactr://svc/a"}); !IsUnavailable(err) {
			t.Fatalf("Runs.Create expected IsUnavailable, got %v", err)
		}
		if _, err := c.Secrets.Put(context.Background(), "KEY", []byte("val")); !IsUnavailable(err) {
			t.Fatalf("Secrets.Put expected IsUnavailable, got %v", err)
		}
		if _, err := c.Runs.Unblock(context.Background(), "act-1", nil); !IsUnavailable(err) {
			t.Fatalf("Runs.Unblock expected IsUnavailable, got %v", err)
		}

		if runCreateCalls.Load() != 1 || secretPutCalls.Load() != 1 || unblockCalls.Load() != 1 {
			t.Fatalf("mutations retried unexpectedly: create=%d putSecret=%d unblock=%d",
				runCreateCalls.Load(), secretPutCalls.Load(), unblockCalls.Load())
		}
	})
}

func TestWireErrorMappingAndRedaction(t *testing.T) {
	const rawAPI = "en_api_WIRE_REDACTION_SECRET_7788"
	const rawJWT = "eyJhbGciOiJFUzI1NiJ9.WIRE_JWT_PAYLOAD_9900.sig"
	const rawSecret = "SUPER_SECRET_WIRE_VALUE_1122"

	h := newLoopbackHarness(t, rawAPI)
	h.authHandler = func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		_ = json.NewEncoder(w).Encode(tokenExchangeResp{AccessToken: rawJWT, ExpiresIn: 900})
	}

	c, err := New(context.Background(),
		WithServerURL(h.server.URL),
		WithAPIToken(rawAPI),
		WithWorkspace("acme"),
		withRetryPolicy(wire.RetryPolicy{MaxAttempts: 1}),
	)
	if err != nil {
		t.Fatalf("New: %v", err)
	}

	cases := []struct {
		cc    connect.Code
		want  Code
		check func(error) bool
	}{
		{connect.CodeUnauthenticated, CodeUnauthenticated, IsUnauthenticated},
		{connect.CodePermissionDenied, CodePermissionDenied, IsPermissionDenied},
		{connect.CodeNotFound, CodeNotFound, IsNotFound},
		{connect.CodeFailedPrecondition, CodeFailedPrecondition, IsFailedPrecondition},
		{connect.CodeInvalidArgument, CodeInvalidArgument, IsInvalidArgument},
		{connect.CodeResourceExhausted, CodeResourceExhausted, IsResourceExhausted},
		{connect.CodeUnavailable, CodeUnavailable, IsUnavailable},
		{connect.CodeDeadlineExceeded, CodeUnavailable, IsUnavailable},
		{connect.CodeInternal, CodeUnknown, func(e error) bool { return hasCode(e, CodeUnknown) }},
	}
	for _, tc := range cases {
		h.flowHandler.getFlow = func(_ context.Context, _ *connect.Request[v1.GetFlowRequest]) (*connect.Response[v1.GetFlowResponse], error) {
			return nil, connect.NewError(tc.cc, errors.New("server error"))
		}
		_, err := c.Flows.Get(context.Background(), "enactr://svc/err")
		if !tc.check(err) {
			t.Fatalf("Connect %v mapped to %v, want code %s", tc.cc, err, tc.want)
		}
		for _, leaked := range []string{rawAPI, rawJWT} {
			if strings.Contains(err.Error(), leaked) {
				t.Fatalf("error leaked secret %q: %v", leaked, err)
			}
		}
	}

	// Verify slog JSON output and json.Marshal redact Client, tokenManager, and SecretBytes.
	var logBuf bytes.Buffer
	logger := slog.New(slog.NewJSONHandler(&logBuf, nil))
	logger.Info("sdk state",
		"client", c,
		"tokens", c.tokens,
		"secret", SecretBytes(rawSecret),
	)
	logOut := logBuf.String()
	for _, s := range []string{rawAPI, rawJWT, rawSecret} {
		if strings.Contains(logOut, s) {
			t.Fatalf("slog output leaked %q: %s", s, logOut)
		}
	}
	if !strings.Contains(logOut, "[REDACTED]") {
		t.Fatalf("slog output missing [REDACTED]: %s", logOut)
	}
}

func TestWireLazyPagination(t *testing.T) {
	const apiToken = "en_api_pagination_test"

	t.Run("Flows.All and Runs.All walk pages and stop on early break", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var flowPages, runPages atomic.Int32

		h.flowHandler.listFlows = func(_ context.Context, req *connect.Request[v1.ListFlowsRequest]) (*connect.Response[v1.ListFlowsResponse], error) {
			flowPages.Add(1)
			switch req.Msg.GetPageToken() {
			case "":
				return connect.NewResponse(&v1.ListFlowsResponse{
					Flows:         []*v1.Flow{{Id: "f1"}, {Id: "f2"}},
					NextPageToken: "p2",
				}), nil
			case "p2":
				return connect.NewResponse(&v1.ListFlowsResponse{
					Flows:         []*v1.Flow{{Id: "f3"}, {Id: "f4"}},
					NextPageToken: "p3",
				}), nil
			case "p3":
				return connect.NewResponse(&v1.ListFlowsResponse{
					Flows: []*v1.Flow{{Id: "f5"}},
				}), nil
			default:
				return nil, connect.NewError(connect.CodeInvalidArgument, errors.New("unexpected page token"))
			}
		}

		h.runHandler.listRuns = func(_ context.Context, req *connect.Request[v1.ListRunsRequest]) (*connect.Response[v1.ListRunsResponse], error) {
			runPages.Add(1)
			switch req.Msg.GetPageToken() {
			case "":
				return connect.NewResponse(&v1.ListRunsResponse{
					Runs:          []*v1.Run{{Id: "r1"}, {Id: "r2"}},
					NextPageToken: "rp2",
				}), nil
			case "rp2":
				return connect.NewResponse(&v1.ListRunsResponse{
					Runs:          []*v1.Run{{Id: "r3"}},
					NextPageToken: "rp3",
				}), nil
			default:
				return connect.NewResponse(&v1.ListRunsResponse{Runs: []*v1.Run{{Id: "r4"}}}), nil
			}
		}

		c, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		// Full walk of Flows.All (3 pages -> 5 flows).
		var flowIDs []string
		for f, err := range c.Flows.All(context.Background(), ListFlowsOptions{PageSize: 2}) {
			if err != nil {
				t.Fatalf("Flows.All error: %v", err)
			}
			flowIDs = append(flowIDs, f.ID)
		}
		if strings.Join(flowIDs, ",") != "f1,f2,f3,f4,f5" || flowPages.Load() != 3 {
			t.Fatalf("Flows.All full walk = %v (pages=%d)", flowIDs, flowPages.Load())
		}

		// Early break on Flows.All after 2 items (only 1 page fetched!).
		flowPages.Store(0)
		var partialFlows []string
		for f, err := range c.Flows.All(context.Background(), ListFlowsOptions{}) {
			if err != nil {
				t.Fatalf("Flows.All early break error: %v", err)
			}
			partialFlows = append(partialFlows, f.ID)
			if len(partialFlows) == 2 {
				break
			}
		}
		if flowPages.Load() != 1 {
			t.Fatalf("Flows.All fetched %d pages on early break, want 1", flowPages.Load())
		}

		// Runs.All early break on page 2 after 3rd item (never fetches page 3).
		var runIDs []string
		for r, err := range c.Runs.All(context.Background(), ListRunsOptions{FlowRef: "enactr://svc/a"}) {
			if err != nil {
				t.Fatalf("Runs.All error: %v", err)
			}
			runIDs = append(runIDs, r.ID)
			if len(runIDs) == 3 {
				break
			}
		}
		if strings.Join(runIDs, ",") != "r1,r2,r3" || runPages.Load() != 2 {
			t.Fatalf("Runs.All early break = %v (pages=%d, want 2)", runIDs, runPages.Load())
		}
	})

	t.Run("Secrets.AllEvents walks descending before_id, stops on break, and guards non-decreasing cursor", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var eventCalls atomic.Int32
		var seenBeforeIDs []int64
		var mu sync.Mutex

		// 75 events descending from ID 200 down to 126 -> page 1 (50), page 2 (25).
		h.secretHandler.listSecretEvents = func(_ context.Context, req *connect.Request[v1.ListSecretEventsRequest]) (*connect.Response[v1.ListSecretEventsResponse], error) {
			eventCalls.Add(1)
			before := req.Msg.GetBeforeId()
			mu.Lock()
			seenBeforeIDs = append(seenBeforeIDs, before)
			mu.Unlock()

			limit := int(req.Msg.GetLimit())
			startID := int64(200)
			if before > 0 {
				startID = before - 1
			}
			var out []*v1.WorkspaceSecretEvent
			for id := startID; id >= 126 && len(out) < limit; id-- {
				out = append(out, &v1.WorkspaceSecretEvent{Id: id, EventType: "secret.read"})
			}
			return connect.NewResponse(&v1.ListSecretEventsResponse{Events: out}), nil
		}

		c, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		var count int
		for ev, err := range c.Secrets.AllEvents(context.Background(), "DB_PASS") {
			if err != nil {
				t.Fatalf("AllEvents error: %v", err)
			}
			if ev.ID <= 0 {
				t.Fatalf("unexpected event ID %d", ev.ID)
			}
			count++
		}
		if count != 75 || eventCalls.Load() != 2 {
			t.Fatalf("AllEvents full walk count=%d calls=%d, want 75 and 2", count, eventCalls.Load())
		}
		if len(seenBeforeIDs) != 2 || seenBeforeIDs[0] != 0 || seenBeforeIDs[1] != 151 {
			t.Fatalf("seenBeforeIDs = %v, want [0 151]", seenBeforeIDs)
		}

		// Early break after 5 items fetches only page 1.
		eventCalls.Store(0)
		seen := 0
		for _, err := range c.Secrets.AllEvents(context.Background(), "DB_PASS") {
			if err != nil {
				t.Fatalf("AllEvents early break error: %v", err)
			}
			seen++
			if seen == 5 {
				break
			}
		}
		if eventCalls.Load() != 1 {
			t.Fatalf("AllEvents early break fetched %d pages, want 1", eventCalls.Load())
		}

		// Non-decreasing cursor guard terminates safely instead of looping infinitely.
		eventCalls.Store(0)
		h.secretHandler.listSecretEvents = func(_ context.Context, req *connect.Request[v1.ListSecretEventsRequest]) (*connect.Response[v1.ListSecretEventsResponse], error) {
			eventCalls.Add(1)
			out := make([]*v1.WorkspaceSecretEvent, req.Msg.GetLimit())
			for i := range out {
				out[i] = &v1.WorkspaceSecretEvent{Id: 100, EventType: "stuck"}
			}
			return connect.NewResponse(&v1.ListSecretEventsResponse{Events: out}), nil
		}
		stuckCount := 0
		for _, err := range c.Secrets.AllEvents(context.Background(), "DB_PASS") {
			if err != nil {
				t.Fatalf("AllEvents stuck cursor error: %v", err)
			}
			stuckCount++
		}
		if eventCalls.Load() != 2 {
			t.Fatalf("stuck cursor guard expected 2 calls (initial + detected non-decreasing), got %d", eventCalls.Load())
		}
		if stuckCount != 100 {
			t.Fatalf("stuckCount = %d, want 100", stuckCount)
		}
	})
}

func TestWireAdaptiveRunsWait(t *testing.T) {
	const apiToken = "en_api_wait_test"

	t.Run("queued -> blocked -> succeeded callbacks and single OnBlockedAction per UUID", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		var poll atomic.Int32
		h.runHandler.getRun = func(_ context.Context, req *connect.Request[v1.GetRunRequest]) (*connect.Response[v1.GetRunResponse], error) {
			n := poll.Add(1)
			switch n {
			case 1:
				return connect.NewResponse(&v1.GetRunResponse{
					Run: &v1.Run{Id: "run-1", Number: 7, State: "queued"},
				}), nil
			case 2, 3:
				return connect.NewResponse(&v1.GetRunResponse{
					Run: &v1.Run{Id: "run-1", Number: 7, State: "running"},
					Graph: &v1.ActionGraph{Entries: []*v1.ActionGraphEntry{
						{Action: &v1.Action{Id: "gate-uuid-1", Key: "approve", State: "blocked"}},
					}},
				}), nil
			default:
				return connect.NewResponse(&v1.GetRunResponse{
					Run: &v1.Run{Id: "run-1", Number: 7, State: "succeeded", IsTerminal: true},
					Graph: &v1.ActionGraph{Entries: []*v1.ActionGraphEntry{
						{Action: &v1.Action{Id: "gate-uuid-1", Key: "approve", State: "passed", IsTerminal: true}},
					}},
				}), nil
			}
		}

		c, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		var stateChanges []string
		var blockedIDs []string
		snap, err := c.Runs.Wait(context.Background(), "enactr://svc/payments", 7, WaitOptions{
			MaxPollInterval: 10 * time.Millisecond,
			OnStateChange: func(s *RunSnapshot) {
				stateChanges = append(stateChanges, s.Run.State)
			},
			OnBlockedAction: func(a *Action) {
				blockedIDs = append(blockedIDs, a.ID)
			},
		})
		if err != nil {
			t.Fatalf("Runs.Wait: %v", err)
		}
		if snap.Run.State != "succeeded" || !snap.Run.IsTerminal {
			t.Fatalf("unexpected final snapshot: %+v", snap.Run)
		}
		if strings.Join(stateChanges, ",") != "queued,running,succeeded" {
			t.Fatalf("stateChanges = %v, want [queued running succeeded]", stateChanges)
		}
		if strings.Join(blockedIDs, ",") != "gate-uuid-1" {
			t.Fatalf("OnBlockedAction called %v, want once for gate-uuid-1", blockedIDs)
		}
	})

	t.Run("StopOnBlocked returns immediately on run-level and action-level block", func(t *testing.T) {
		for _, tc := range []struct {
			name string
			resp *v1.GetRunResponse
		}{
			{
				name: "run-level untrusted PR block",
				resp: &v1.GetRunResponse{Run: &v1.Run{Id: "run-pr", Number: 2, State: "blocked"}},
			},
			{
				name: "action-level gate block",
				resp: &v1.GetRunResponse{
					Run: &v1.Run{Id: "run-gate", Number: 3, State: "running"},
					Graph: &v1.ActionGraph{Entries: []*v1.ActionGraphEntry{
						{Action: &v1.Action{Id: "act-block-1", State: "blocked"}},
					}},
				},
			},
		} {
			t.Run(tc.name, func(t *testing.T) {
				h := newLoopbackHarness(t, apiToken)
				var calls atomic.Int32
				h.runHandler.getRun = func(_ context.Context, _ *connect.Request[v1.GetRunRequest]) (*connect.Response[v1.GetRunResponse], error) {
					calls.Add(1)
					return connect.NewResponse(tc.resp), nil
				}
				c, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
				if err != nil {
					t.Fatalf("New: %v", err)
				}
				snap, err := c.Runs.Wait(context.Background(), "enactr://svc/payments", 2, WaitOptions{
					MaxPollInterval: 10 * time.Millisecond,
					StopOnBlocked:   true,
				})
				if err != nil {
					t.Fatalf("StopOnBlocked Wait error: %v", err)
				}
				if snap == nil || calls.Load() != 1 {
					t.Fatalf("expected immediate return on poll 1, calls=%d", calls.Load())
				}
			})
		}
	})

	t.Run("Wait enforces Timeout and ctx cancellation", func(t *testing.T) {
		h := newLoopbackHarness(t, apiToken)
		h.runHandler.getRun = func(_ context.Context, _ *connect.Request[v1.GetRunRequest]) (*connect.Response[v1.GetRunResponse], error) {
			return connect.NewResponse(&v1.GetRunResponse{
				Run: &v1.Run{Id: "run-hang", Number: 9, State: "running"},
			}), nil
		}
		c, err := New(context.Background(), WithServerURL(h.server.URL), WithAPIToken(apiToken))
		if err != nil {
			t.Fatalf("New: %v", err)
		}

		if _, err := c.Runs.Wait(context.Background(), "enactr://svc/payments", 9, WaitOptions{
			Timeout:         40 * time.Millisecond,
			MaxPollInterval: 10 * time.Millisecond,
		}); !errors.Is(err, context.DeadlineExceeded) {
			t.Fatalf("Wait timeout expected DeadlineExceeded, got %v", err)
		}

		ctx, cancel := context.WithCancel(context.Background())
		go func() {
			time.Sleep(25 * time.Millisecond)
			cancel()
		}()
		if _, err := c.Runs.Wait(ctx, "enactr://svc/payments", 9, WaitOptions{
			MaxPollInterval: 10 * time.Millisecond,
		}); !errors.Is(err, context.Canceled) {
			t.Fatalf("Wait cancel expected context.Canceled, got %v", err)
		}
	})
}

func TestWireAllControlPlaneServicesRoundTrip(t *testing.T) {
	const apiToken = "en_api_roundtrip_test"
	h := newLoopbackHarness(t, apiToken)

	// Record tri-state scope on MetadataService requests.
	type scopeRecord struct {
		op    string
		isSet bool
		val   string
	}
	var scopes []scopeRecord
	var scopeMu sync.Mutex
	recordScope := func(op string, s *string) {
		scopeMu.Lock()
		defer scopeMu.Unlock()
		if s == nil {
			scopes = append(scopes, scopeRecord{op: op, isSet: false})
		} else {
			scopes = append(scopes, scopeRecord{op: op, isSet: true, val: *s})
		}
	}

	nowPB := timestamppb.New(time.Date(2026, 6, 15, 10, 0, 0, 0, time.UTC))
	h.metadataHandler.getMetadata = func(_ context.Context, req *connect.Request[v1.GetMetadataRequest]) (*connect.Response[v1.GetMetadataResponse], error) {
		recordScope("get", req.Msg.Scope)
		return connect.NewResponse(&v1.GetMetadataResponse{
			Metadata: &v1.Metadata{
				FlowId:    "flow-1",
				Scope:     req.Msg.GetScope(),
				Key:       req.Msg.GetKey(),
				Value:     "sha256:abc",
				CreatedAt: nowPB,
				UpdatedAt: nowPB,
			},
		}), nil
	}
	h.metadataHandler.listMetadata = func(_ context.Context, req *connect.Request[v1.ListMetadataRequest]) (*connect.Response[v1.ListMetadataResponse], error) {
		recordScope("list", req.Msg.Scope)
		return connect.NewResponse(&v1.ListMetadataResponse{
			Metadata: []*v1.Metadata{{FlowId: "flow-1", Scope: req.Msg.GetScope(), Key: "k1", Value: "v1"}},
		}), nil
	}
	h.metadataHandler.deleteMetadata = func(_ context.Context, req *connect.Request[v1.DeleteMetadataRequest]) (*connect.Response[v1.DeleteMetadataResponse], error) {
		recordScope("delete", req.Msg.Scope)
		return connect.NewResponse(&v1.DeleteMetadataResponse{}), nil
	}

	c, err := New(context.Background(),
		WithServerURL(h.server.URL),
		WithAPIToken(apiToken),
		WithWorkspace("acme"),
	)
	if err != nil {
		t.Fatalf("New: %v", err)
	}
	ctx := context.Background()

	// Flows
	if info, err := c.Flows.Get(ctx, "enactr://svc/payments"); err != nil || info.ID != "flow-1" {
		t.Fatalf("Flows.Get = (%+v, %v)", info, err)
	}
	if _, err := c.Flows.List(ctx, ListFlowsOptions{PageSize: 10}); err != nil {
		t.Fatalf("Flows.List: %v", err)
	}
	if res, err := c.Flows.Put(ctx, "enactr://svc/payments", "actions:\n  - command: true\n"); err != nil || res.SHA != "sha-put" {
		t.Fatalf("Flows.Put = (%+v, %v)", res, err)
	}
	if res, err := c.Flows.PutFlow(ctx, "enactr://svc/payments", flow.New("Demo").Add(flow.Command("ok").Run("true")).Build()); err != nil || res.SHA != "sha-put" {
		t.Fatalf("Flows.PutFlow = (%+v, %v)", res, err)
	}
	if src, err := c.Flows.GetSource(ctx, "enactr://svc/payments"); err != nil || src.SHA != "sha-src" {
		t.Fatalf("Flows.GetSource = (%+v, %v)", src, err)
	}
	if info, err := c.Flows.Disable(ctx, "enactr://svc/payments", "maintenance"); err != nil || info.State != "disabled" {
		t.Fatalf("Flows.Disable = (%+v, %v)", info, err)
	}
	if info, err := c.Flows.Enable(ctx, "enactr://svc/payments"); err != nil || info.State != "active" {
		t.Fatalf("Flows.Enable = (%+v, %v)", info, err)
	}
	if err := c.Flows.Delete(ctx, "enactr://svc/payments"); err != nil {
		t.Fatalf("Flows.Delete: %v", err)
	}

	// Runs
	if run, err := c.Runs.Create(ctx, CreateRunInput{FlowRef: "enactr://svc/payments", Ref: "main", Inputs: map[string]string{"env": "prod"}}); err != nil || run.ID != "run-1" {
		t.Fatalf("Runs.Create = (%+v, %v)", run, err)
	}
	if di, err := c.Runs.GetDispatchInputs(ctx, "enactr://svc/payments", "main"); err != nil || len(di.Inputs) != 1 {
		t.Fatalf("Runs.GetDispatchInputs = (%+v, %v)", di, err)
	}
	if snap, err := c.Runs.Get(ctx, "enactr://svc/payments", 1); err != nil || snap.Run.Number != 1 {
		t.Fatalf("Runs.Get = (%+v, %v)", snap, err)
	}
	if _, err := c.Runs.List(ctx, ListRunsOptions{FlowRef: "enactr://svc/payments"}); err != nil {
		t.Fatalf("Runs.List: %v", err)
	}
	if run, err := c.Runs.Cancel(ctx, "enactr://svc/payments", 1); err != nil || run.State != "canceled" {
		t.Fatalf("Runs.Cancel = (%+v, %v)", run, err)
	}
	if run, err := c.Runs.Retry(ctx, "enactr://svc/payments", 1, true); err != nil || run.Attempt != 2 {
		t.Fatalf("Runs.Retry = (%+v, %v)", run, err)
	}
	if run, err := c.Runs.Approve(ctx, "enactr://svc/payments#1"); err != nil || !run.Trusted {
		t.Fatalf("Runs.Approve = (%+v, %v)", run, err)
	}
	if act, err := c.Runs.Unblock(ctx, "act-1", map[string]string{"ticket": "CHG-1"}); err != nil || act.ID != "act-1" {
		t.Fatalf("Runs.Unblock = (%+v, %v)", act, err)
	}
	if err := c.Runs.SetMetaData(ctx, "run-1", "release.version", "1.2.3"); err != nil {
		t.Fatalf("Runs.SetMetaData: %v", err)
	}
	if val, err := c.Runs.GetMetaData(ctx, "run-1", "release.version"); err != nil || val != "val-for-release.version" {
		t.Fatalf("Runs.GetMetaData = (%q, %v)", val, err)
	}
	if ann, err := c.Runs.CreateAnnotation(ctx, CreateAnnotationInput{RunID: "run-1", ActionID: "act-1", Style: AnnotationSuccess, Body: "ok"}); err != nil || ann.ID != "ann-1" {
		t.Fatalf("Runs.CreateAnnotation = (%+v, %v)", ann, err)
	}

	// Metadata tri-state scope on wire: nil vs GlobalScope() ("") vs "staging".
	staging := "staging"
	if _, err := c.Metadata.Get(ctx, "enactr://svc/payments", "digest", nil); err != nil {
		t.Fatalf("Metadata.Get(nil): %v", err)
	}
	if _, err := c.Metadata.Get(ctx, "enactr://svc/payments", "digest", GlobalScope()); err != nil {
		t.Fatalf("Metadata.Get(GlobalScope): %v", err)
	}
	if _, err := c.Metadata.Get(ctx, "enactr://svc/payments", "digest", &staging); err != nil {
		t.Fatalf("Metadata.Get(staging): %v", err)
	}
	if _, err := c.Metadata.List(ctx, "enactr://svc/payments", GlobalScope()); err != nil {
		t.Fatalf("Metadata.List(GlobalScope): %v", err)
	}
	if err := c.Metadata.Delete(ctx, "enactr://svc/payments", "digest", &staging); err != nil {
		t.Fatalf("Metadata.Delete(staging): %v", err)
	}

	wantScopes := []scopeRecord{
		{op: "get", isSet: false},
		{op: "get", isSet: true, val: ""},
		{op: "get", isSet: true, val: "staging"},
		{op: "list", isSet: true, val: ""},
		{op: "delete", isSet: true, val: "staging"},
	}
	if len(scopes) != len(wantScopes) {
		t.Fatalf("recorded scopes = %+v, want %+v", scopes, wantScopes)
	}
	for i := range wantScopes {
		if scopes[i] != wantScopes[i] {
			t.Fatalf("scope[%d] = %+v, want %+v", i, scopes[i], wantScopes[i])
		}
	}

	// Secrets
	if sec, err := c.Secrets.Put(ctx, "DB_PASS", []byte("s3cr3t")); err != nil || sec.Name != "DB_PASS" {
		t.Fatalf("Secrets.Put = (%+v, %v)", sec, err)
	}
	if secs, err := c.Secrets.List(ctx); err != nil || len(secs) != 1 || secs[0].Name != "DB_PASS" {
		t.Fatalf("Secrets.List = (%+v, %v)", secs, err)
	}
	if _, err := c.Secrets.ListEvents(ctx, "DB_PASS", 10, 0); err != nil {
		t.Fatalf("Secrets.ListEvents: %v", err)
	}
	if err := c.Secrets.Delete(ctx, "DB_PASS"); err != nil {
		t.Fatalf("Secrets.Delete: %v", err)
	}

	// Variables
	if v, err := c.Variables.Put(ctx, "REGION", "us-east-1"); err != nil || v.Value != "us-east-1" {
		t.Fatalf("Variables.Put = (%+v, %v)", v, err)
	}
	if v, err := c.Variables.Get(ctx, "REGION"); err != nil || v.Value != "us-east-1" {
		t.Fatalf("Variables.Get = (%+v, %v)", v, err)
	}
	if vs, err := c.Variables.List(ctx); err != nil || len(vs) != 1 {
		t.Fatalf("Variables.List = (%+v, %v)", vs, err)
	}
	if err := c.Variables.Delete(ctx, "REGION"); err != nil {
		t.Fatalf("Variables.Delete: %v", err)
	}
}
