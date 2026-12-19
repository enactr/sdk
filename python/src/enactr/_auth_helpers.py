"""Internal authentication helpers: credential redaction, URL/env guards, and retry math."""

from __future__ import annotations

import hmac
import math
import os
import random
from collections.abc import Mapping
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
from urllib.parse import urlparse

import httpx

from enactr._version import SDK_VERSION
from enactr.errors import (
    ConfigError,
    InvalidArgumentError,
    PermissionDeniedError,
    UnauthenticatedError,
    UnavailableError,
)

USER_AGENT = f"enactr-sdk-python/{SDK_VERSION}"

_LOOPBACK_HOSTS = frozenset({"localhost", "127.0.0.1", "::1"})
_RETRYABLE_HTTP_STATUSES = frozenset({429, 502, 503, 504})
_MAX_ATTEMPTS = 3
_RETRY_BASE_SECONDS = 0.25
_RETRY_CAP_SECONDS = 2.0


class RedactedToken:
    """Wrapper around sensitive credentials that never reveals its value in repr or str."""

    __slots__ = ("_value",)

    def __init__(self, value: str) -> None:
        self._value = value

    def expose(self) -> str:
        return self._value

    def __bool__(self) -> bool:
        return bool(self._value)

    def __repr__(self) -> str:
        return "[REDACTED]"

    def __str__(self) -> str:
        return "[REDACTED]"

    def __eq__(self, other: object) -> bool:
        if isinstance(other, RedactedToken):
            return hmac.compare_digest(self._value, other._value)
        return NotImplemented


def normalize_and_validate_server_url(
    server_url: str,
    *,
    allow_insecure_http: bool = False,
) -> str:
    """Normalize server_url and reject non-loopback plaintext http:// unless explicitly permitted."""
    cleaned = server_url.strip().rstrip("/")
    if not cleaned:
        raise ConfigError("server_url must not be empty")

    try:
        parsed = urlparse(cleaned)
        _ = parsed.port
    except ValueError as exc:
        raise ConfigError(f"server_url is malformed: {server_url!r}") from exc

    scheme = (parsed.scheme or "").lower()
    host = (parsed.hostname or "").lower()

    if scheme not in {"http", "https"} or not host:
        raise ConfigError(f"server_url must be a valid http(s) URL, got {server_url!r}")

    if scheme == "http" and host not in _LOOPBACK_HOSTS and not allow_insecure_http:
        raise ConfigError(
            "Plaintext http:// is only permitted for loopback hosts "
            "(localhost, 127.0.0.1, [::1]) unless allow_insecure_http=True"
        )
    return cleaned


def check_env_mutual_exclusion(env: Mapping[str, str] | None = None) -> None:
    """Fail immediately if both ENACTR_TOKEN and ENACTR_ACTION_TOKEN are set."""
    source = os.environ if env is None else env
    has_api_token = bool(source.get("ENACTR_TOKEN", "").strip())
    has_action_token = bool(source.get("ENACTR_ACTION_TOKEN", "").strip())
    if has_api_token and has_action_token:
        raise ConfigError(
            "Both ENACTR_TOKEN and ENACTR_ACTION_TOKEN are set; they are mutually exclusive. "
            "Pass an explicit api_token to EnactrClient(...) when calling workspace APIs from inside an action pod."
        )


def compute_refresh_at(obtained_at: float, expires_in: float) -> float:
    """Compute proactive refresh timestamp: obtained_at + max(expires_in - 120, expires_in / 2)."""
    if expires_in <= 0:
        return obtained_at
    return obtained_at + max(expires_in - 120.0, expires_in / 2.0)


def parse_retry_after(
    response: httpx.Response, *, now: datetime | None = None
) -> float | None:
    """Parse numeric seconds or RFC 7231 HTTP-date Retry-After header if present."""
    raw = response.headers.get("retry-after")
    if raw is None:
        return None
    cleaned = raw.strip()
    if not cleaned:
        return None
    try:
        delay = float(cleaned)
    except ValueError:
        try:
            dt = parsedate_to_datetime(cleaned)
        except (TypeError, ValueError):
            return None
        if dt.tzinfo is None:
            dt = dt.replace(tzinfo=timezone.utc)
        ref = now if now is not None else datetime.now(timezone.utc)
        delay = (dt - ref).total_seconds()
    if not math.isfinite(delay):
        return None
    return max(0.0, delay)


def compute_retry_delay(
    attempt: int,
    retry_after: float | None = None,
    cap: float = _RETRY_CAP_SECONDS,
    *,
    max_delay: float | None = None,
) -> float:
    """Full-jitter exponential backoff capped at `cap`, or `retry_after`, bounded by `max_delay`."""
    if retry_after is not None:
        delay = max(0.0, retry_after) if math.isfinite(retry_after) else 0.0
    else:
        upper = min(_RETRY_BASE_SECONDS * (2.0 ** (attempt - 1)), cap)
        delay = random.uniform(0.0, max(0.0, upper))
    if max_delay is not None:
        return max(0.0, min(delay, max_delay))
    return delay


def parse_exchange_response(response: httpx.Response) -> tuple[RedactedToken, float]:
    status = response.status_code
    if status == 401:
        raise UnauthenticatedError("Token exchange rejected (HTTP 401)")
    if status == 403:
        raise PermissionDeniedError("Token exchange forbidden (HTTP 403)")
    if status == 400:
        raise InvalidArgumentError("Token exchange rejected malformed request (HTTP 400)")
    if status != 200:
        raise UnavailableError(f"Token exchange failed with HTTP {status}")

    try:
        payload = response.json()
    except ValueError as exc:
        raise UnavailableError("Token exchange returned invalid JSON") from exc

    access_token = payload.get("access_token") if isinstance(payload, dict) else None
    expires_in = payload.get("expires_in", 900) if isinstance(payload, dict) else None
    if not isinstance(access_token, str) or not access_token:
        raise UnavailableError("Token exchange response missing access_token")
    if (
        isinstance(expires_in, bool)
        or not isinstance(expires_in, (int, float))
        or not math.isfinite(expires_in)
    ):
        raise UnavailableError("Token exchange response has invalid expires_in")
    return RedactedToken(access_token), float(expires_in)
