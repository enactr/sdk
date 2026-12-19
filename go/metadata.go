package enactr

import (
	"context"

	"connectrpc.com/connect"

	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
)

// MetadataClient provides persistent per-flow metadata operations.
type MetadataClient struct {
	raw enactrv1connect.MetadataServiceClient
}

// GlobalScope returns a pointer to "" selecting the flow's global metadata scope.
func GlobalScope() *string {
	s := ""
	return &s
}

// Get retrieves the latest metadata value for (flowRef, key, scope).
func (c *MetadataClient) Get(ctx context.Context, flowRef, key string, scope *string) (*Metadata, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	if err := validateMetadataKey(key); err != nil {
		return nil, err
	}
	resp, err := c.raw.GetMetadata(ctx, connect.NewRequest(&v1.GetMetadataRequest{
		FlowRef: flowRef,
		Key:     key,
		Scope:   scope,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return MetadataFromProto(resp.Msg.GetMetadata()), nil
}

// List retrieves every metadata entry in one scope of flowRef, ordered by key.
func (c *MetadataClient) List(ctx context.Context, flowRef string, scope *string) ([]*Metadata, error) {
	if err := validateFlowRef(flowRef); err != nil {
		return nil, err
	}
	resp, err := c.raw.ListMetadata(ctx, connect.NewRequest(&v1.ListMetadataRequest{
		FlowRef: flowRef,
		Scope:   scope,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	out := make([]*Metadata, 0, len(resp.Msg.GetMetadata()))
	for _, m := range resp.Msg.GetMetadata() {
		out = append(out, MetadataFromProto(m))
	}
	return out, nil
}

// Delete removes a metadata key from (flowRef, scope).
func (c *MetadataClient) Delete(ctx context.Context, flowRef, key string, scope *string) error {
	if err := validateFlowRef(flowRef); err != nil {
		return err
	}
	if err := validateMetadataKey(key); err != nil {
		return err
	}
	_, err := c.raw.DeleteMetadata(ctx, connect.NewRequest(&v1.DeleteMetadataRequest{
		FlowRef: flowRef,
		Key:     key,
		Scope:   scope,
	}))
	return MapConnectError(err)
}
