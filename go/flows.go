package enactr

import (
	"context"
	"iter"

	"connectrpc.com/connect"

	"github.com/enactr/sdk-go/flow"
	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
)

// FlowClient provides control-plane operations on Enactr flows.
type FlowClient struct {
	raw enactrv1connect.FlowServiceClient
}

// ListFlowsOptions filters and orders Flows.List and Flows.All.
type ListFlowsOptions struct {
	PageSize      int32
	PageToken     string
	Query         string
	Health        []FlowHealth
	IdleDays      int32
	Sort          FlowSort
	RepositoryRef string
}

// Get retrieves metadata for a single flow reference.
func (c *FlowClient) Get(ctx context.Context, flowRef string) (*FlowInfo, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.GetFlow(ctx, connect.NewRequest(&v1.GetFlowRequest{
		FlowRef: flowRef,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return flowFromProto(resp.Msg.GetFlow()), nil
}

// List retrieves one page of flows matching opts.
func (c *FlowClient) List(ctx context.Context, opts ListFlowsOptions) (*FlowPage, error) {
	health := make([]v1.FlowHealth, 0, len(opts.Health))
	for _, h := range opts.Health {
		health = append(health, v1.FlowHealth(h))
	}
	resp, err := c.raw.ListFlows(ctx, connect.NewRequest(&v1.ListFlowsRequest{
		PageSize:      opts.PageSize,
		PageToken:     opts.PageToken,
		Query:         opts.Query,
		Health:        health,
		IdleDays:      opts.IdleDays,
		Sort:          v1.FlowSort(opts.Sort),
		RepositoryRef: opts.RepositoryRef,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	flows := make([]*FlowInfo, 0, len(resp.Msg.GetFlows()))
	for _, f := range resp.Msg.GetFlows() {
		flows = append(flows, flowFromProto(f))
	}
	return &FlowPage{
		Flows:         flows,
		NextPageToken: resp.Msg.GetNextPageToken(),
		TotalCount:    resp.Msg.GetTotalCount(),
	}, nil
}

// All lazily iterates over every flow matching opts using page_token pagination.
func (c *FlowClient) All(ctx context.Context, opts ListFlowsOptions) iter.Seq2[*FlowInfo, error] {
	return func(yield func(*FlowInfo, error) bool) {
		cur := opts
		for {
			page, err := c.List(ctx, cur)
			if err != nil {
				yield(nil, err)
				return
			}
			for _, f := range page.Flows {
				if !yield(f, nil) {
					return
				}
			}
			if page.NextPageToken == "" || len(page.Flows) == 0 {
				return
			}
			cur.PageToken = page.NextPageToken
		}
	}
}

// Put creates or updates an `enactr://` flow from raw YAML content.
func (c *FlowClient) Put(ctx context.Context, flowRef, content string) (*PutFlowResult, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.PutFlow(ctx, connect.NewRequest(&v1.PutFlowRequest{
		FlowRef: flowRef,
		Content: content,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return &PutFlowResult{
		Flow: flowFromProto(resp.Msg.GetFlow()),
		SHA:  resp.Msg.GetSha(),
	}, nil
}

// PutFlow validates f locally, serializes it to YAML, and writes it to an `enactr://` flow.
func (c *FlowClient) PutFlow(ctx context.Context, flowRef string, f *flow.Flow) (*PutFlowResult, error) {
	if f == nil {
		return nil, &Error{Code: CodeInvalidArgument, Message: "flow must not be nil"}
	}
	raw, err := f.ToYAML()
	if err != nil {
		return nil, err
	}
	return c.Put(ctx, flowRef, string(raw))
}

// GetSource retrieves the YAML source and SHA for a flow.
func (c *FlowClient) GetSource(ctx context.Context, flowRef string) (*FlowSource, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.GetFlowSource(ctx, connect.NewRequest(&v1.GetFlowSourceRequest{
		FlowRef: flowRef,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return &FlowSource{
		Content: resp.Msg.GetContent(),
		SHA:     resp.Msg.GetSha(),
	}, nil
}

// Delete removes an `enactr://` flow.
func (c *FlowClient) Delete(ctx context.Context, flowRef string) error {
	if err := validateFlowRef(flowRef); err != nil {
		return err
	}
	_, err := c.raw.DeleteFlow(ctx, connect.NewRequest(&v1.DeleteFlowRequest{
		FlowRef: flowRef,
	}))
	return MapConnectError(err)
}

// Disable disables a flow with an optional human-readable reason.
func (c *FlowClient) Disable(ctx context.Context, flowRef, reason string) (*FlowInfo, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.DisableFlow(ctx, connect.NewRequest(&v1.DisableFlowRequest{
		FlowRef: flowRef,
		Reason:  reason,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return flowFromProto(resp.Msg.GetFlow()), nil
}

// Enable re-enables a previously disabled flow.
func (c *FlowClient) Enable(ctx context.Context, flowRef string) (*FlowInfo, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.EnableFlow(ctx, connect.NewRequest(&v1.EnableFlowRequest{
		FlowRef: flowRef,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return flowFromProto(resp.Msg.GetFlow()), nil
}
