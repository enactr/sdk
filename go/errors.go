package enactr

import (
	"context"
	"errors"
	"fmt"
	"unicode/utf8"

	"connectrpc.com/connect"

	"github.com/enactr/sdk-go/internal/wire"
)

// Code categorizes Enactr SDK errors.
type Code string

const (
	CodeNotFound           Code = "not_found"
	CodePermissionDenied   Code = "permission_denied"
	CodeUnauthenticated    Code = "unauthenticated"
	CodeFailedPrecondition Code = "failed_precondition"
	CodeInvalidArgument    Code = "invalid_argument"
	CodeResourceExhausted  Code = "resource_exhausted"
	CodeUnavailable        Code = "unavailable"
	CodeConfig             Code = "config"
	CodeUnknown            Code = "unknown"
)

// Error is the typed error returned by Enactr SDK operations.
type Error struct {
	Code    Code
	Message string
	Err     error
}

func (e *Error) Error() string {
	if e.Message != "" {
		return fmt.Sprintf("enactr: %s: %s", e.Code, e.Message)
	}
	if e.Err != nil {
		return fmt.Sprintf("enactr: %s: %v", e.Code, e.Err)
	}
	return fmt.Sprintf("enactr: %s", e.Code)
}

func (e *Error) Unwrap() error { return e.Err }

// Is matches context.DeadlineExceeded when the error wraps a Connect
// CodeDeadlineExceeded response, so callers checking errors.Is(err,
// context.DeadlineExceeded) observe deterministic behavior regardless of
// whether the client deadline or server Connect-Timeout-Ms fires first.
func (e *Error) Is(target error) bool {
	if target == context.DeadlineExceeded {
		var cErr *connect.Error
		return errors.As(e.Err, &cErr) && cErr.Code() == connect.CodeDeadlineExceeded
	}
	return false
}

func hasCode(err error, code Code) bool {
	var target *Error
	return errors.As(err, &target) && target.Code == code
}

// IsNotFound reports whether err represents a NotFound error.
func IsNotFound(err error) bool { return hasCode(err, CodeNotFound) }

// IsPermissionDenied reports whether err represents a PermissionDenied error.
func IsPermissionDenied(err error) bool { return hasCode(err, CodePermissionDenied) }

// IsUnauthenticated reports whether err represents an Unauthenticated error.
func IsUnauthenticated(err error) bool { return hasCode(err, CodeUnauthenticated) }

// IsFailedPrecondition reports whether err represents a FailedPrecondition error.
func IsFailedPrecondition(err error) bool { return hasCode(err, CodeFailedPrecondition) }

// IsResourceExhausted reports whether err represents a ResourceExhausted error.
func IsResourceExhausted(err error) bool { return hasCode(err, CodeResourceExhausted) }

// IsInvalidArgument reports whether err represents an InvalidArgument error.
func IsInvalidArgument(err error) bool { return hasCode(err, CodeInvalidArgument) }

// IsUnavailable reports whether err represents an Unavailable error.
func IsUnavailable(err error) bool { return hasCode(err, CodeUnavailable) }

// IsConfig reports whether err represents a local configuration error.
func IsConfig(err error) bool { return hasCode(err, CodeConfig) }

// MapConnectError converts a ConnectRPC or transport error into a typed *Error,
// preserving native context cancellation/deadline errors.
func MapConnectError(err error) error {
	if err == nil {
		return nil
	}
	var existing *Error
	if errors.As(err, &existing) {
		return err
	}
	if errors.Is(err, context.Canceled) || errors.Is(err, context.DeadlineExceeded) {
		return err
	}
	var cErr *connect.Error
	if !errors.As(err, &cErr) {
		return &Error{Code: CodeUnknown, Message: err.Error(), Err: err}
	}
	code := CodeUnknown
	switch cErr.Code() {
	case connect.CodeUnauthenticated:
		code = CodeUnauthenticated
	case connect.CodePermissionDenied:
		code = CodePermissionDenied
	case connect.CodeNotFound:
		code = CodeNotFound
	case connect.CodeFailedPrecondition:
		code = CodeFailedPrecondition
	case connect.CodeInvalidArgument:
		code = CodeInvalidArgument
	case connect.CodeResourceExhausted:
		code = CodeResourceExhausted
	case connect.CodeUnavailable, connect.CodeDeadlineExceeded:
		code = CodeUnavailable
	}
	return &Error{
		Code:    code,
		Message: cErr.Message(),
		Err:     cErr,
	}
}

func validateFlowRef(flowRef string) error {
	if !wire.ValidFlowRef(flowRef) {
		return &Error{Code: CodeInvalidArgument, Message: "flow_ref must be a valid <scheme>://<path> reference"}
	}
	return nil
}

func validateFlowRefAndRun(flowRef string, runNumber int32) error {
	if err := validateFlowRef(flowRef); err != nil {
		return err
	}
	if runNumber <= 0 {
		return &Error{Code: CodeInvalidArgument, Message: "run_number must be > 0"}
	}
	return nil
}

func validateMetadataKey(key string) error {
	if !wire.ValidMetadataKey(key) {
		return &Error{Code: CodeInvalidArgument, Message: "metadata key must be 1..=255 chars matching ^[A-Za-z0-9][A-Za-z0-9._-]*$"}
	}
	return nil
}

func validateMetadataValue(value string) error {
	if len(value) > wire.MaxMetadataValueBytes {
		return &Error{Code: CodeInvalidArgument, Message: "metadata value exceeds 32 KiB limit"}
	}
	if !utf8.ValidString(value) {
		return &Error{Code: CodeInvalidArgument, Message: "metadata value must be valid UTF-8"}
	}
	return nil
}
