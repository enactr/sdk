package actionctx

import (
	"context"
	"encoding/json"
	"fmt"
	"log/slog"
	"os"
	"unicode/utf8"

	"connectrpc.com/connect"

	enactr "github.com/enactr/sdk-go"
	"github.com/enactr/sdk-go/flow"
	runtimev1 "github.com/enactr/sdk-go/gen/enactr/runtime/v1"
	"github.com/enactr/sdk-go/gen/enactr/runtime/v1/runtimev1connect"
	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
	"github.com/enactr/sdk-go/internal/wire"
)

// Context holds the in-pod action runtime environment (`ENACTR_*`) and
// authenticated unary ConnectRPC clients backed directly by ENACTR_ACTION_TOKEN
// (zero /auth/token exchange).
type Context struct {
	RunID, FlowID, Flow, FlowRef, FlowSHA string
	RunNumber, RunAttempt                 int32
	RunMessage, RunURL                    string
	ActionID, ActionKey, Label            string
	Ref, RefName, RefType, SHA            string
	EventName, EventAction, EventPath     string
	BaseRef, HeadRef, HeadSHA             string
	PullRequest                           int
	Repository, RepositoryOwner           string
	RepositoryID, RepositoryURL           string
	RepositorySSHURL                      string
	Actor, TriggeringActor                string
	ParallelJob, ParallelJobCount         int
	AgentID, AgentName                    string
	Workspace                             string
	Tag                                   string
	Trusted                               bool
	CacheDir                              string
	Inputs                                map[string]string
	UnblockInputs                         map[string]string

	serverURL   string
	actionToken wire.SecretToken
	actionCtx   runtimev1connect.ActionContextServiceClient
	runs        enactrv1connect.RunServiceClient
	metadata    enactrv1connect.MetadataServiceClient
}

// String returns a redacted summary safe for logging and debugging.
func (c *Context) String() string {
	return fmt.Sprintf("actionctx.Context{serverURL=%q, runID=%q, actionID=%q, token=[REDACTED]}", c.serverURL, c.RunID, c.ActionID)
}

// GoString returns a redacted summary safe for %#v formatting.
func (c *Context) GoString() string { return c.String() }

// LogValue implements slog.LogValuer without exposing ENACTR_ACTION_TOKEN.
func (c *Context) LogValue() slog.Value {
	return slog.GroupValue(
		slog.String("server_url", c.serverURL),
		slog.String("run_id", c.RunID),
		slog.String("action_id", c.ActionID),
		slog.String("token", "[REDACTED]"),
	)
}

// ReadEvent decodes the JSON trigger event payload from ENACTR_EVENT_PATH into dst.
func (c *Context) ReadEvent(dst any) error {
	if c.EventPath == "" {
		return &enactr.Error{Code: enactr.CodeNotFound, Message: "ENACTR_EVENT_PATH is not set"}
	}
	raw, err := os.ReadFile(c.EventPath)
	if err != nil {
		return err
	}
	return json.Unmarshal(raw, dst)
}

// UploadActions validates actions offline, serializes them as an `actions:` YAML
// fragment, and splices them into the active run via ActionContextService.UploadActions.
func (c *Context) UploadActions(ctx context.Context, actions []flow.Action) (*enactr.UploadActionsResult, error) {
	yamlBytes, err := flow.ActionsYAML(actions)
	if err != nil {
		return nil, err
	}
	return c.UploadActionsYAML(ctx, string(yamlBytes))
}

// UploadActionsYAML uploads a raw `actions:` YAML fragment directly via
// ActionContextService.UploadActions.
func (c *Context) UploadActionsYAML(ctx context.Context, actionsYAML string) (*enactr.UploadActionsResult, error) {
	if actionsYAML == "" {
		return nil, &enactr.Error{Code: enactr.CodeInvalidArgument, Message: "actions YAML must not be empty"}
	}
	resp, err := c.actionCtx.UploadActions(ctx, connect.NewRequest(&runtimev1.UploadActionsRequest{
		RunId:       c.RunID,
		ActionId:    c.ActionID,
		ActionsYaml: actionsYAML,
	}))
	if err != nil {
		return nil, enactr.MapConnectError(err)
	}
	inserted := make([]*enactr.Action, 0, len(resp.Msg.GetInsertedActions()))
	for _, a := range resp.Msg.GetInsertedActions() {
		inserted = append(inserted, enactr.ActionFromProto(a))
	}
	return &enactr.UploadActionsResult{
		ActionsCreated:  resp.Msg.GetActionsCreated(),
		InsertedActions: inserted,
	}, nil
}

// SetRunMetadata writes a key/value entry on the active run.
func (c *Context) SetRunMetadata(ctx context.Context, key, value string) error {
	if !wire.ValidMetadataKey(key) {
		return &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "metadata key must be 1..=255 chars matching ^[A-Za-z0-9][A-Za-z0-9._-]*$",
		}
	}
	if len(value) > wire.MaxMetadataValueBytes {
		return &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "metadata value exceeds 32 KiB limit",
		}
	}
	if !utf8.ValidString(value) {
		return &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "metadata value must be valid UTF-8",
		}
	}
	_, err := c.runs.SetMetaData(ctx, connect.NewRequest(&v1.SetMetaDataRequest{
		RunId: c.RunID,
		Key:   key,
		Value: value,
	}))
	return enactr.MapConnectError(err)
}

// GetRunMetadata reads a key/value entry from the active run.
func (c *Context) GetRunMetadata(ctx context.Context, key string) (string, error) {
	if key == "" {
		return "", &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "metadata key is required",
		}
	}
	resp, err := c.runs.GetMetaData(ctx, connect.NewRequest(&v1.GetMetaDataRequest{
		RunId: c.RunID,
		Key:   key,
	}))
	if err != nil {
		return "", enactr.MapConnectError(err)
	}
	return resp.Msg.GetValue(), nil
}

// SetFlowMetadata writes persistent per-flow metadata in the active run's scope
// via ActionContextService.SetMetadata.
func (c *Context) SetFlowMetadata(ctx context.Context, key, value string) (*enactr.Metadata, error) {
	if !wire.ValidMetadataKey(key) {
		return nil, &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "flow metadata key must be 1..=255 chars matching ^[A-Za-z0-9][A-Za-z0-9._-]*$",
		}
	}
	if len(value) > wire.MaxMetadataValueBytes {
		return nil, &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "flow metadata value exceeds 32 KiB limit",
		}
	}
	if !utf8.ValidString(value) {
		return nil, &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "flow metadata value must be valid UTF-8",
		}
	}
	resp, err := c.actionCtx.SetMetadata(ctx, connect.NewRequest(&runtimev1.SetMetadataRequest{
		Key:   key,
		Value: value,
	}))
	if err != nil {
		return nil, enactr.MapConnectError(err)
	}
	return enactr.MetadataFromProto(resp.Msg.GetMetadata()), nil
}

// GetFlowMetadata reads persistent flow metadata. Pass flowRef="" to read the
// current flow and scope=nil to read the current run's scope.
func (c *Context) GetFlowMetadata(ctx context.Context, flowRef, key string, scope *string) (*enactr.Metadata, error) {
	if flowRef != "" && !wire.ValidFlowRef(flowRef) {
		return nil, &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "flow_ref must be a valid <scheme>://<path> reference",
		}
	}
	if !wire.ValidMetadataKey(key) {
		return nil, &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "flow metadata key must be 1..=255 chars matching ^[A-Za-z0-9][A-Za-z0-9._-]*$",
		}
	}
	resp, err := c.metadata.GetMetadata(ctx, connect.NewRequest(&v1.GetMetadataRequest{
		FlowRef: flowRef,
		Key:     key,
		Scope:   scope,
	}))
	if err != nil {
		return nil, enactr.MapConnectError(err)
	}
	return enactr.MetadataFromProto(resp.Msg.GetMetadata()), nil
}

// ListFlowMetadata lists persistent flow metadata. Pass flowRef="" to list the
// current flow and scope=nil to list the current run's scope.
func (c *Context) ListFlowMetadata(ctx context.Context, flowRef string, scope *string) ([]*enactr.Metadata, error) {
	if flowRef != "" && !wire.ValidFlowRef(flowRef) {
		return nil, &enactr.Error{
			Code:    enactr.CodeInvalidArgument,
			Message: "flow_ref must be a valid <scheme>://<path> reference",
		}
	}
	resp, err := c.metadata.ListMetadata(ctx, connect.NewRequest(&v1.ListMetadataRequest{
		FlowRef: flowRef,
		Scope:   scope,
	}))
	if err != nil {
		return nil, enactr.MapConnectError(err)
	}
	out := make([]*enactr.Metadata, 0, len(resp.Msg.GetMetadata()))
	for _, m := range resp.Msg.GetMetadata() {
		out = append(out, enactr.MetadataFromProto(m))
	}
	return out, nil
}

// Annotate attaches a Markdown annotation to the current action and run.
func (c *Context) Annotate(ctx context.Context, style enactr.AnnotationStyle, body string) (*enactr.Annotation, error) {
	resp, err := c.runs.CreateAnnotation(ctx, connect.NewRequest(&v1.CreateAnnotationRequest{
		RunId:    c.RunID,
		ActionId: c.ActionID,
		Style:    string(style),
		Body:     body,
	}))
	if err != nil {
		return nil, enactr.MapConnectError(err)
	}
	return enactr.AnnotationFromProto(resp.Msg.GetAnnotation()), nil
}

// AnnotateRun attaches a run-level Markdown annotation (empty action_id).
func (c *Context) AnnotateRun(ctx context.Context, style enactr.AnnotationStyle, body string) (*enactr.Annotation, error) {
	resp, err := c.runs.CreateAnnotation(ctx, connect.NewRequest(&v1.CreateAnnotationRequest{
		RunId: c.RunID,
		Style: string(style),
		Body:  body,
	}))
	if err != nil {
		return nil, enactr.MapConnectError(err)
	}
	return enactr.AnnotationFromProto(resp.Msg.GetAnnotation()), nil
}
