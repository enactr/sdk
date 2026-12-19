package enactr

import (
	"context"
	"unicode/utf8"

	"connectrpc.com/connect"

	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
	"github.com/enactr/sdk-go/internal/wire"
)

// VariableClient provides plaintext workspace variable management.
type VariableClient struct {
	raw enactrv1connect.VariableServiceClient
}

// Put creates or replaces a named workspace variable (valid UTF-8, <= 64 KiB).
func (c *VariableClient) Put(ctx context.Context, name, value string) (*WorkspaceVariable, error) {
	if name == "" {
		return nil, &Error{Code: CodeInvalidArgument, Message: "variable name is required"}
	}
	if len(value) > wire.MaxSecretBytes {
		return nil, &Error{Code: CodeInvalidArgument, Message: "variable value exceeds 64 KiB limit"}
	}
	if !utf8.ValidString(value) {
		return nil, &Error{Code: CodeInvalidArgument, Message: "variable value must be valid UTF-8"}
	}
	resp, err := c.raw.PutVariable(ctx, connect.NewRequest(&v1.PutVariableRequest{
		Name:  name,
		Value: value,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return variableFromProto(resp.Msg.GetVariable()), nil
}

// Get retrieves a named workspace variable.
func (c *VariableClient) Get(ctx context.Context, name string) (*WorkspaceVariable, error) {
	resp, err := c.raw.GetVariable(ctx, connect.NewRequest(&v1.GetVariableRequest{
		Name: name,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return variableFromProto(resp.Msg.GetVariable()), nil
}

// List retrieves all workspace variables.
func (c *VariableClient) List(ctx context.Context) ([]*WorkspaceVariable, error) {
	resp, err := c.raw.ListVariables(ctx, connect.NewRequest(&v1.ListVariablesRequest{}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	out := make([]*WorkspaceVariable, 0, len(resp.Msg.GetVariables()))
	for _, v := range resp.Msg.GetVariables() {
		out = append(out, variableFromProto(v))
	}
	return out, nil
}

// Delete removes a named workspace variable.
func (c *VariableClient) Delete(ctx context.Context, name string) error {
	_, err := c.raw.DeleteVariable(ctx, connect.NewRequest(&v1.DeleteVariableRequest{
		Name: name,
	}))
	return MapConnectError(err)
}

func variableFromProto(p *v1.WorkspaceVariable) *WorkspaceVariable {
	if p == nil {
		return nil
	}
	return &WorkspaceVariable{
		ID:          p.GetId(),
		Name:        p.GetName(),
		Value:       p.GetValue(),
		WorkspaceID: p.GetWorkspaceId(),
		CreatedBy:   p.GetCreatedBy(),
		CreatedAt:   pbTime(p.GetCreatedAt()),
		UpdatedAt:   pbTime(p.GetUpdatedAt()),
	}
}
