package enactr

import (
	"context"
	"iter"

	"connectrpc.com/connect"

	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
)

// RunClient provides control-plane operations on flow runs and actions.
type RunClient struct {
	raw enactrv1connect.RunServiceClient
}

// CreateRunInput configures Runs.Create.
type CreateRunInput struct {
	FlowRef  string
	Ref      string
	Inputs   map[string]string
	Env      map[string]string
	MetaData map[string]string
}

// ListRunsOptions filters Runs.List and Runs.All.
type ListRunsOptions struct {
	FlowRef   string
	State     string
	PageSize  int32
	PageToken string
}

// CreateAnnotationInput configures Runs.CreateAnnotation.
type CreateAnnotationInput struct {
	RunID    string
	ActionID string
	Style    AnnotationStyle
	Body     string
}

// Create dispatches a new run for a flow.
func (c *RunClient) Create(ctx context.Context, in CreateRunInput) (*Run, error) {
	if err := validateFlowRef(in.FlowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.CreateRun(ctx, connect.NewRequest(&v1.CreateRunRequest{
		FlowRef:  in.FlowRef,
		Ref:      in.Ref,
		Inputs:   in.Inputs,
		Env:      in.Env,
		MetaData: in.MetaData,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return runFromProto(resp.Msg.GetRun()), nil
}

// GetDispatchInputs inspects the declared dispatch inputs for a flow at ref.
func (c *RunClient) GetDispatchInputs(ctx context.Context, flowRef, ref string) (*DispatchInputs, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.GetDispatchInputs(ctx, connect.NewRequest(&v1.GetDispatchInputsRequest{
		FlowRef: flowRef,
		Ref:     ref,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	inputs := make([]*DispatchInput, 0, len(resp.Msg.GetInputs()))
	for _, in := range resp.Msg.GetInputs() {
		inputs = append(inputs, dispatchInputFromProto(in))
	}
	return &DispatchInputs{
		Ref:     resp.Msg.GetRef(),
		RefType: resp.Msg.GetRefType(),
		SHA:     resp.Msg.GetSha(),
		Inputs:  inputs,
	}, nil
}

// Get retrieves the full snapshot (run, graph, URLs, annotations) for a run.
func (c *RunClient) Get(ctx context.Context, flowRef string, runNumber int32) (*RunSnapshot, error) {
	if err := validateFlowRefAndRun(flowRef, runNumber); err != nil {
		return nil, err
	}
	resp, err := c.raw.GetRun(ctx, connect.NewRequest(&v1.GetRunRequest{
		FlowRef:   flowRef,
		RunNumber: runNumber,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	var graph *ActionGraph
	if g := resp.Msg.GetGraph(); g != nil {
		entries := make([]*ActionGraphEntry, 0, len(g.GetEntries()))
		for _, e := range g.GetEntries() {
			entries = append(entries, &ActionGraphEntry{
				Kind:                e.GetKind(),
				Level:               e.GetLevel(),
				Action:              ActionFromProto(e.GetAction()),
				FanoutKind:          e.GetFanoutKind(),
				AggregateState:      e.GetAggregateState(),
				AggregateStartedAt:  pbTime(e.GetAggregateStartedAt()),
				AggregateFinishedAt: pbTime(e.GetAggregateFinishedAt()),
				Count:               e.GetCount(),
				Label:               e.GetLabel(),
			})
		}
		graph = &ActionGraph{Entries: entries}
	}
	annots := make([]*Annotation, 0, len(resp.Msg.GetAnnotations()))
	for _, a := range resp.Msg.GetAnnotations() {
		annots = append(annots, AnnotationFromProto(a))
	}
	return &RunSnapshot{
		Run:                 runFromProto(resp.Msg.GetRun()),
		Graph:               graph,
		CommitURL:           resp.Msg.GetCommitUrl(),
		HeadCommitURL:       resp.Msg.GetHeadCommitUrl(),
		PullRequestURL:      resp.Msg.GetPullRequestUrl(),
		SupersededActionIDs: resp.Msg.GetSupersededActionIds(),
		Annotations:         annots,
	}, nil
}

// List retrieves one page of runs matching opts.
func (c *RunClient) List(ctx context.Context, opts ListRunsOptions) (*RunPage, error) {
	resp, err := c.raw.ListRuns(ctx, connect.NewRequest(&v1.ListRunsRequest{
		FlowRef:   opts.FlowRef,
		State:     opts.State,
		PageSize:  opts.PageSize,
		PageToken: opts.PageToken,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	runs := make([]*Run, 0, len(resp.Msg.GetRuns()))
	for _, r := range resp.Msg.GetRuns() {
		runs = append(runs, runFromProto(r))
	}
	return &RunPage{
		Runs:          runs,
		NextPageToken: resp.Msg.GetNextPageToken(),
	}, nil
}

// All lazily iterates over every run matching opts using page_token pagination.
func (c *RunClient) All(ctx context.Context, opts ListRunsOptions) iter.Seq2[*Run, error] {
	return func(yield func(*Run, error) bool) {
		cur := opts
		for {
			page, err := c.List(ctx, cur)
			if err != nil {
				yield(nil, err)
				return
			}
			for _, r := range page.Runs {
				if !yield(r, nil) {
					return
				}
			}
			if page.NextPageToken == "" || len(page.Runs) == 0 {
				return
			}
			cur.PageToken = page.NextPageToken
		}
	}
}

// Cancel cancels an active run.
func (c *RunClient) Cancel(ctx context.Context, flowRef string, runNumber int32) (*Run, error) {
	if err := validateFlowRefAndRun(flowRef, runNumber); err != nil {
		return nil, err
	}
	resp, err := c.raw.CancelRun(ctx, connect.NewRequest(&v1.CancelRunRequest{
		FlowRef:   flowRef,
		RunNumber: runNumber,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return runFromProto(resp.Msg.GetRun()), nil
}

// Retry retries a run (either failed frontier only or full graph).
func (c *RunClient) Retry(ctx context.Context, flowRef string, runNumber int32, failedOnly bool) (*Run, error) {
	if err := validateFlowRefAndRun(flowRef, runNumber); err != nil {
		return nil, err
	}
	resp, err := c.raw.RetryRun(ctx, connect.NewRequest(&v1.RetryRunRequest{
		FlowRef:    flowRef,
		RunNumber:  runNumber,
		FailedOnly: failedOnly,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return runFromProto(resp.Msg.GetRun()), nil
}

// Approve admits a run-level blocked untrusted fork PR run ("<flow_ref>#<number>").
func (c *RunClient) Approve(ctx context.Context, runRef string) (*Run, error) {
	resp, err := c.raw.ApproveRun(ctx, connect.NewRequest(&v1.ApproveRunRequest{
		RunRef: runRef,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return runFromProto(resp.Msg.GetRun()), nil
}

// Unblock unblocks an action-level block or input gate.
func (c *RunClient) Unblock(ctx context.Context, actionID string, fields map[string]string) (*Action, error) {
	resp, err := c.raw.UnblockAction(ctx, connect.NewRequest(&v1.UnblockActionRequest{
		ActionId: actionID,
		Fields:   fields,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return ActionFromProto(resp.Msg.GetAction()), nil
}

// SetMetaData writes a run-scoped key/value entry.
func (c *RunClient) SetMetaData(ctx context.Context, runID, key, value string) error {
	if runID == "" {
		return &Error{Code: CodeInvalidArgument, Message: "run_id is required"}
	}
	if err := validateMetadataKey(key); err != nil {
		return err
	}
	if err := validateMetadataValue(value); err != nil {
		return err
	}
	_, err := c.raw.SetMetaData(ctx, connect.NewRequest(&v1.SetMetaDataRequest{
		RunId: runID,
		Key:   key,
		Value: value,
	}))
	return MapConnectError(err)
}

// GetMetaData reads a run-scoped key/value entry.
func (c *RunClient) GetMetaData(ctx context.Context, runID, key string) (string, error) {
	if runID == "" {
		return "", &Error{Code: CodeInvalidArgument, Message: "run_id is required"}
	}
	if key == "" {
		return "", &Error{Code: CodeInvalidArgument, Message: "metadata key is required"}
	}
	resp, err := c.raw.GetMetaData(ctx, connect.NewRequest(&v1.GetMetaDataRequest{
		RunId: runID,
		Key:   key,
	}))
	if err != nil {
		return "", MapConnectError(err)
	}
	return resp.Msg.GetValue(), nil
}

// CreateAnnotation attaches a Markdown annotation to a run or action.
func (c *RunClient) CreateAnnotation(ctx context.Context, in CreateAnnotationInput) (*Annotation, error) {
	resp, err := c.raw.CreateAnnotation(ctx, connect.NewRequest(&v1.CreateAnnotationRequest{
		RunId:    in.RunID,
		ActionId: in.ActionID,
		Style:    string(in.Style),
		Body:     in.Body,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return AnnotationFromProto(resp.Msg.GetAnnotation()), nil
}
