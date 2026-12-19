package enactr

import (
	"context"
	"iter"
	"log/slog"
	"unicode/utf8"

	"connectrpc.com/connect"

	v1 "github.com/enactr/sdk-go/gen/enactr/v1"
	"github.com/enactr/sdk-go/gen/enactr/v1/enactrv1connect"
	"github.com/enactr/sdk-go/internal/wire"
)

const defaultSecretEventsPageSize int32 = 50

// SecretBytes is a redacted byte slice wrapper safe for logging and formatting.
type SecretBytes []byte

// String always returns "[REDACTED]".
func (SecretBytes) String() string { return "[REDACTED]" }

// GoString always returns "[REDACTED]".
func (SecretBytes) GoString() string { return "[REDACTED]" }

// LogValue implements slog.LogValuer returning "[REDACTED]".
func (SecretBytes) LogValue() slog.Value { return slog.StringValue("[REDACTED]") }

// MarshalText implements encoding.TextMarshaler returning "[REDACTED]".
func (SecretBytes) MarshalText() ([]byte, error) { return []byte("[REDACTED]"), nil }

// MarshalJSON implements json.Marshaler returning `"[REDACTED]"`.
func (SecretBytes) MarshalJSON() ([]byte, error) { return []byte(`"[REDACTED]"`), nil }

// SecretClient provides write-only workspace secret management and audit event queries.
type SecretClient struct {
	raw enactrv1connect.SecretServiceClient
}

// Put creates or replaces a named workspace secret (non-empty valid UTF-8, <= 64 KiB).
func (c *SecretClient) Put(ctx context.Context, name string, value []byte) (*WorkspaceSecret, error) {
	if name == "" {
		return nil, &Error{Code: CodeInvalidArgument, Message: "secret name is required"}
	}
	if len(value) == 0 {
		return nil, &Error{Code: CodeInvalidArgument, Message: "secret value must not be empty"}
	}
	if len(value) > wire.MaxSecretBytes {
		return nil, &Error{Code: CodeInvalidArgument, Message: "secret value exceeds 64 KiB limit"}
	}
	if !utf8.Valid(value) {
		return nil, &Error{Code: CodeInvalidArgument, Message: "secret value must be valid UTF-8"}
	}
	resp, err := c.raw.PutSecret(ctx, connect.NewRequest(&v1.PutSecretRequest{
		Name:  name,
		Value: value,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	return secretFromProto(resp.Msg.GetSecret()), nil
}

// List returns secret names and metadata only (never values).
func (c *SecretClient) List(ctx context.Context) ([]*WorkspaceSecret, error) {
	resp, err := c.raw.ListSecrets(ctx, connect.NewRequest(&v1.ListSecretsRequest{}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	out := make([]*WorkspaceSecret, 0, len(resp.Msg.GetSecrets()))
	for _, s := range resp.Msg.GetSecrets() {
		out = append(out, secretFromProto(s))
	}
	return out, nil
}

// Delete deletes a named workspace secret.
func (c *SecretClient) Delete(ctx context.Context, name string) error {
	_, err := c.raw.DeleteSecret(ctx, connect.NewRequest(&v1.DeleteSecretRequest{
		Name: name,
	}))
	return MapConnectError(err)
}

// ListEvents fetches one page of secret audit events newest-first.
func (c *SecretClient) ListEvents(ctx context.Context, name string, limit int32, beforeID int64) ([]*WorkspaceSecretEvent, error) {
	resp, err := c.raw.ListSecretEvents(ctx, connect.NewRequest(&v1.ListSecretEventsRequest{
		Name:     name,
		Limit:    limit,
		BeforeId: beforeID,
	}))
	if err != nil {
		return nil, MapConnectError(err)
	}
	out := make([]*WorkspaceSecretEvent, 0, len(resp.Msg.GetEvents()))
	for _, e := range resp.Msg.GetEvents() {
		out = append(out, secretEventFromProto(e))
	}
	return out, nil
}

// AllEvents lazily walks secret audit events newest-first using descending
// before_id pagination. Breaking out of the range loop stops fetching pages immediately.
func (c *SecretClient) AllEvents(ctx context.Context, name string) iter.Seq2[*WorkspaceSecretEvent, error] {
	return func(yield func(*WorkspaceSecretEvent, error) bool) {
		var beforeID int64
		limit := defaultSecretEventsPageSize
		for {
			events, err := c.ListEvents(ctx, name, limit, beforeID)
			if err != nil {
				yield(nil, err)
				return
			}
			for _, ev := range events {
				if !yield(ev, nil) {
					return
				}
			}
			if len(events) == 0 || len(events) < int(limit) {
				return
			}
			nextBeforeID := events[len(events)-1].ID
			if nextBeforeID <= 0 || (beforeID > 0 && nextBeforeID >= beforeID) {
				return
			}
			beforeID = nextBeforeID
		}
	}
}

func secretFromProto(p *v1.WorkspaceSecret) *WorkspaceSecret {
	if p == nil {
		return nil
	}
	return &WorkspaceSecret{
		ID:          p.GetId(),
		Name:        p.GetName(),
		WorkspaceID: p.GetWorkspaceId(),
		CreatedBy:   p.GetCreatedBy(),
		CreatedAt:   pbTime(p.GetCreatedAt()),
		UpdatedAt:   pbTime(p.GetUpdatedAt()),
	}
}

func secretEventFromProto(p *v1.WorkspaceSecretEvent) *WorkspaceSecretEvent {
	if p == nil {
		return nil
	}
	return &WorkspaceSecretEvent{
		ID:           p.GetId(),
		EventType:    p.GetEventType(),
		SecretNames:  p.GetSecretNames(),
		ActorID:      p.GetActorId(),
		ActionID:     p.GetActionId(),
		RunID:        p.GetRunId(),
		CreatedAt:    pbTime(p.GetCreatedAt()),
		ActorDisplay: p.GetActorDisplay(),
		FlowName:     p.GetFlowName(),
		RunNumber:    p.GetRunNumber(),
		ActionLabel:  p.GetActionLabel(),
	}
}
