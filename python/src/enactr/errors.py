"""Typed exception hierarchy and ConnectRPC error code mapping for the Enactr SDK."""

from __future__ import annotations

import json
from typing import Any


class EnactrError(Exception):
    """Base exception for all Enactr SDK errors."""

    default_code: str = "unknown"

    def __init__(
        self,
        message: str,
        *,
        code: str | None = None,
        details: Any = None,
    ) -> None:
        self.code: str = code or self.default_code
        self.message: str = message
        self.details: Any = details
        super().__init__(self._format_message())

    def _format_message(self) -> str:
        if self.code:
            return f"{self.code}: {self.message}"
        return self.message

    def __str__(self) -> str:
        return self._format_message()

    def __repr__(self) -> str:
        return f"{type(self).__name__}(code={self.code!r}, message={self.message!r})"


class ConfigError(EnactrError):
    """Client or environment configuration error."""

    default_code = "config_error"


class UnauthenticatedError(EnactrError):
    """Invalid, expired, or revoked credentials."""

    default_code = "unauthenticated"


class PermissionDeniedError(EnactrError):
    """Caller lacks the workspace role or grant required for the operation."""

    default_code = "permission_denied"


class NotFoundError(EnactrError):
    """Requested flow, run, metadata key, variable, or workspace was not found."""

    default_code = "not_found"


class FailedPreconditionError(EnactrError):
    """Operation rejected due to current resource state (e.g. disabled flow or non-blocked action)."""

    default_code = "failed_precondition"


class InvalidArgumentError(EnactrError):
    """Request contained invalid parameters, references, or payload bounds."""

    default_code = "invalid_argument"


class ResourceExhaustedError(EnactrError):
    """Quota, key count, action limit, or rate limit exceeded."""

    default_code = "resource_exhausted"


class UnavailableError(EnactrError):
    """Transient transport, timeout, or upstream server unavailability."""

    default_code = "unavailable"


class FlowValidationError(EnactrError):
    """Offline structural validation failure for a Flow or dynamic action slice."""

    default_code = "flow_validation_error"


CONNECT_CODE_TO_ERROR: dict[str, type[EnactrError]] = {
    "unauthenticated": UnauthenticatedError,
    "permission_denied": PermissionDeniedError,
    "not_found": NotFoundError,
    "failed_precondition": FailedPreconditionError,
    "invalid_argument": InvalidArgumentError,
    "resource_exhausted": ResourceExhaustedError,
    "unavailable": UnavailableError,
    "deadline_exceeded": UnavailableError,
}

HTTP_STATUS_TO_CONNECT_CODE: dict[int, str] = {
    400: "invalid_argument",
    401: "unauthenticated",
    403: "permission_denied",
    404: "not_found",
    408: "deadline_exceeded",
    409: "aborted",
    412: "failed_precondition",
    429: "unavailable",
    499: "canceled",
    500: "internal",
    501: "unimplemented",
    502: "unavailable",
    503: "unavailable",
    504: "unavailable",
}


def error_from_connect(
    code: str,
    message: str,
    details: Any = None,
) -> EnactrError:
    """Instantiate the typed EnactrError matching a Connect error code."""
    normalized = code.strip().lower() if code else "unknown"
    exc_cls = CONNECT_CODE_TO_ERROR.get(normalized, EnactrError)
    return exc_cls(message or normalized, code=normalized, details=details)


def error_from_http_response(status_code: int, body: bytes) -> tuple[EnactrError, str]:
    """Decode a non-200 ConnectRPC HTTP response into a typed EnactrError and Connect code."""
    code: str | None = None
    message: str | None = None
    details: Any = None

    if body:
        try:
            payload = json.loads(body.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            payload = None
        if isinstance(payload, dict):
            raw_code = payload.get("code")
            if isinstance(raw_code, str) and raw_code.strip():
                code = raw_code.strip().lower()
            raw_message = payload.get("message")
            if isinstance(raw_message, str) and raw_message:
                message = raw_message
            details = payload.get("details")

    resolved_code = code or HTTP_STATUS_TO_CONNECT_CODE.get(status_code, "unknown")
    resolved_message = message or f"HTTP {status_code} ({resolved_code})"
    return error_from_connect(resolved_code, resolved_message, details=details), resolved_code
