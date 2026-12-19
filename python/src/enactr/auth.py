"""Authentication, singleflight ES256 token exchange, URL/env guards, and credential redaction."""

from __future__ import annotations

import asyncio
import threading
import time
from collections.abc import Awaitable, Callable
from dataclasses import dataclass

import httpx

from enactr._auth_helpers import (
    _MAX_ATTEMPTS,
    _RETRYABLE_HTTP_STATUSES,
    SDK_VERSION,
    USER_AGENT,
    RedactedToken,
    check_env_mutual_exclusion,
    compute_refresh_at,
    compute_retry_delay,
    normalize_and_validate_server_url,
    parse_exchange_response,
    parse_retry_after,
)
from enactr.errors import ConfigError, PermissionDeniedError, UnauthenticatedError, UnavailableError

__all__ = [
    "AsyncStaticTokenProvider",
    "AsyncTokenManager",
    "RedactedToken",
    "SDK_VERSION",
    "StaticTokenProvider",
    "TokenManager",
    "USER_AGENT",
    "check_env_mutual_exclusion",
    "compute_refresh_at",
    "compute_retry_delay",
    "normalize_and_validate_server_url",
    "parse_retry_after",
]


@dataclass(frozen=True, slots=True)
class _TokenState:
    token: RedactedToken
    refresh_at: float
    generation: int


class TokenManager:
    """Synchronous singleflight ES256 token manager exchanging ENACTR_TOKEN via POST /auth/token."""

    supports_refresh: bool = True

    def __init__(
        self,
        *,
        server_url: str,
        api_token: str,
        http_client: httpx.Client,
        timeout: float = 30.0,
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        cleaned_token = api_token.strip()
        if not cleaned_token:
            raise ConfigError("api_token must not be empty")
        self._server_url = server_url.rstrip("/")
        self._api_token = RedactedToken(cleaned_token)
        self._http = http_client
        self._timeout = timeout
        self._clock = clock
        self._sleep = sleep
        self._lock = threading.RLock()
        self._state: _TokenState | None = None
        self._generation: int = 0

    def get_token(self) -> tuple[RedactedToken, int]:
        state = self._state
        if state is not None and self._clock() < state.refresh_at:
            return state.token, state.generation

        with self._lock:
            state = self._state
            if state is not None and self._clock() < state.refresh_at:
                return state.token, state.generation
            return self._exchange_locked()

    def force_refresh(self, failed_generation: int) -> tuple[RedactedToken, int]:
        with self._lock:
            state = self._state
            if (
                state is not None
                and state.generation != failed_generation
                and self._clock() < state.refresh_at
            ):
                return state.token, state.generation
            return self._exchange_locked()

    def _exchange_locked(self) -> tuple[RedactedToken, int]:
        url = f"{self._server_url}/auth/token"
        headers = {"User-Agent": USER_AGENT, "Content-Type": "application/json"}
        body = {"token": self._api_token.expose()}
        deadline = (self._clock() + self._timeout) if self._timeout > 0 else None

        last_exc: Exception | None = None
        for attempt in range(1, _MAX_ATTEMPTS + 1):
            req_timeout = (deadline - self._clock()) if deadline is not None else self._timeout
            if deadline is not None and req_timeout <= 0:
                raise UnavailableError("Token exchange timed out", code="deadline_exceeded") from last_exc

            try:
                response = self._http.post(url, json=body, headers=headers, timeout=req_timeout)
            except httpx.HTTPError as exc:
                last_exc = exc
                if attempt < _MAX_ATTEMPTS:
                    remaining = (deadline - self._clock()) if deadline is not None else None
                    if remaining is not None and remaining <= 0:
                        raise UnavailableError(
                            f"Token exchange network error: {type(exc).__name__}"
                        ) from exc
                    self._sleep(compute_retry_delay(attempt, max_delay=remaining))
                    continue
                raise UnavailableError(f"Token exchange network error: {type(exc).__name__}") from exc

            if response.status_code in _RETRYABLE_HTTP_STATUSES and attempt < _MAX_ATTEMPTS:
                remaining = (deadline - self._clock()) if deadline is not None else None
                if remaining is not None and remaining <= 0:
                    raise UnavailableError(
                        f"Token exchange failed with HTTP {response.status_code}",
                        code="deadline_exceeded",
                    )
                self._sleep(
                    compute_retry_delay(attempt, parse_retry_after(response), max_delay=remaining)
                )
                continue

            try:
                jwt, expires_in = parse_exchange_response(response)
            except (UnauthenticatedError, PermissionDeniedError):
                self._state = None
                raise

            now = self._clock()
            self._generation += 1
            state = _TokenState(
                token=jwt,
                refresh_at=compute_refresh_at(now, expires_in),
                generation=self._generation,
            )
            self._state = state
            return state.token, state.generation

        raise UnavailableError("Token exchange exhausted retry attempts") from last_exc

    def __repr__(self) -> str:
        return (
            f"TokenManager(server_url={self._server_url!r}, "
            f"cached={self._state is not None}, generation={self._generation})"
        )

    def __str__(self) -> str:
        return repr(self)


class AsyncTokenManager:
    """Asynchronous singleflight ES256 token manager exchanging ENACTR_TOKEN via POST /auth/token."""

    supports_refresh: bool = True

    def __init__(
        self,
        *,
        server_url: str,
        api_token: str,
        http_client: httpx.AsyncClient,
        timeout: float = 30.0,
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], Awaitable[None]] = asyncio.sleep,
    ) -> None:
        cleaned_token = api_token.strip()
        if not cleaned_token:
            raise ConfigError("api_token must not be empty")
        self._server_url = server_url.rstrip("/")
        self._api_token = RedactedToken(cleaned_token)
        self._http = http_client
        self._timeout = timeout
        self._clock = clock
        self._sleep = sleep
        self._lock = asyncio.Lock()
        self._state: _TokenState | None = None
        self._generation: int = 0

    async def get_token(self) -> tuple[RedactedToken, int]:
        state = self._state
        if state is not None and self._clock() < state.refresh_at:
            return state.token, state.generation

        async with self._lock:
            state = self._state
            if state is not None and self._clock() < state.refresh_at:
                return state.token, state.generation
            return await self._exchange_locked()

    async def force_refresh(self, failed_generation: int) -> tuple[RedactedToken, int]:
        async with self._lock:
            state = self._state
            if (
                state is not None
                and state.generation != failed_generation
                and self._clock() < state.refresh_at
            ):
                return state.token, state.generation
            return await self._exchange_locked()

    async def _exchange_locked(self) -> tuple[RedactedToken, int]:
        url = f"{self._server_url}/auth/token"
        headers = {"User-Agent": USER_AGENT, "Content-Type": "application/json"}
        body = {"token": self._api_token.expose()}
        deadline = (self._clock() + self._timeout) if self._timeout > 0 else None

        last_exc: Exception | None = None
        for attempt in range(1, _MAX_ATTEMPTS + 1):
            req_timeout = (deadline - self._clock()) if deadline is not None else self._timeout
            if deadline is not None and req_timeout <= 0:
                raise UnavailableError("Token exchange timed out", code="deadline_exceeded") from last_exc

            try:
                response = await self._http.post(url, json=body, headers=headers, timeout=req_timeout)
            except httpx.HTTPError as exc:
                last_exc = exc
                if attempt < _MAX_ATTEMPTS:
                    remaining = (deadline - self._clock()) if deadline is not None else None
                    if remaining is not None and remaining <= 0:
                        raise UnavailableError(
                            f"Token exchange network error: {type(exc).__name__}"
                        ) from exc
                    await self._sleep(compute_retry_delay(attempt, max_delay=remaining))
                    continue
                raise UnavailableError(f"Token exchange network error: {type(exc).__name__}") from exc

            if response.status_code in _RETRYABLE_HTTP_STATUSES and attempt < _MAX_ATTEMPTS:
                remaining = (deadline - self._clock()) if deadline is not None else None
                if remaining is not None and remaining <= 0:
                    raise UnavailableError(
                        f"Token exchange failed with HTTP {response.status_code}",
                        code="deadline_exceeded",
                    )
                await self._sleep(
                    compute_retry_delay(attempt, parse_retry_after(response), max_delay=remaining)
                )
                continue

            try:
                jwt, expires_in = parse_exchange_response(response)
            except (UnauthenticatedError, PermissionDeniedError):
                self._state = None
                raise

            now = self._clock()
            self._generation += 1
            state = _TokenState(
                token=jwt,
                refresh_at=compute_refresh_at(now, expires_in),
                generation=self._generation,
            )
            self._state = state
            return state.token, state.generation

        raise UnavailableError("Token exchange exhausted retry attempts") from last_exc

    def __repr__(self) -> str:
        return (
            f"AsyncTokenManager(server_url={self._server_url!r}, "
            f"cached={self._state is not None}, generation={self._generation})"
        )

    def __str__(self) -> str:
        return repr(self)


class StaticTokenProvider:
    """Direct bearer token provider for pre-minted ENACTR_ACTION_TOKEN JWTs (zero /auth/token calls)."""

    supports_refresh: bool = False

    def __init__(self, token: str) -> None:
        cleaned = token.strip()
        if not cleaned:
            raise ConfigError("action_token must not be empty")
        self._token = RedactedToken(cleaned)

    def get_token(self) -> tuple[RedactedToken, int]:
        return self._token, 0

    def force_refresh(self, failed_generation: int) -> tuple[RedactedToken, int]:
        raise UnauthenticatedError("Action token cannot be refreshed")

    def __repr__(self) -> str:
        return "StaticTokenProvider(token=[REDACTED])"

    def __str__(self) -> str:
        return repr(self)


class AsyncStaticTokenProvider:
    """Async direct bearer token provider for pre-minted ENACTR_ACTION_TOKEN JWTs."""

    supports_refresh: bool = False

    def __init__(self, token: str) -> None:
        cleaned = token.strip()
        if not cleaned:
            raise ConfigError("action_token must not be empty")
        self._token = RedactedToken(cleaned)

    async def get_token(self) -> tuple[RedactedToken, int]:
        return self._token, 0

    async def force_refresh(self, failed_generation: int) -> tuple[RedactedToken, int]:
        raise UnauthenticatedError("Action token cannot be refreshed")

    def __repr__(self) -> str:
        return "AsyncStaticTokenProvider(token=[REDACTED])"

    def __str__(self) -> str:
        return repr(self)
