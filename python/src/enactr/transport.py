"""Unary ConnectRPC transport over httpx with idempotent-only retries and reactive 401 refresh."""

from __future__ import annotations

import asyncio
import time
from collections.abc import Awaitable, Callable
from typing import Protocol, TypeVar

import httpx
from google.protobuf.message import DecodeError, Message

from enactr.auth import (
    USER_AGENT,
    RedactedToken,
    compute_retry_delay,
    parse_retry_after,
)
from enactr.errors import UnavailableError, error_from_http_response

_RespT = TypeVar("_RespT", bound=Message)

_MAX_READ_ATTEMPTS = 3
_RETRYABLE_HTTP_STATUSES = frozenset({429, 502, 503, 504})
_RETRYABLE_CONNECT_CODES = frozenset({"unavailable"})


class SyncTokenProvider(Protocol):
    supports_refresh: bool

    def get_token(self) -> tuple[RedactedToken, int]: ...

    def force_refresh(self, failed_generation: int) -> tuple[RedactedToken, int]: ...


class AsyncTokenProvider(Protocol):
    supports_refresh: bool

    async def get_token(self) -> tuple[RedactedToken, int]: ...

    async def force_refresh(self, failed_generation: int) -> tuple[RedactedToken, int]: ...


def _build_headers(jwt: RedactedToken, workspace: str | None) -> dict[str, str]:
    headers = {
        "Content-Type": "application/proto",
        "Connect-Protocol-Version": "1",
        "Authorization": f"Bearer {jwt.expose()}",
        "User-Agent": USER_AGENT,
    }
    if workspace:
        headers["enactr-workspace"] = workspace
    return headers


class SyncConnectTransport:
    """Synchronous unary ConnectRPC client over httpx.Client."""

    def __init__(
        self,
        *,
        server_url: str,
        http_client: httpx.Client,
        token_provider: SyncTokenProvider,
        workspace: str | None = None,
        timeout: float = 30.0,
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        self._server_url = server_url.rstrip("/")
        self._http = http_client
        self._auth = token_provider
        self._workspace = workspace.strip() if workspace else None
        self._timeout = timeout
        self._clock = clock
        self._sleep = sleep

    def unary(
        self,
        procedure: str,
        request: Message,
        response_cls: type[_RespT],
        *,
        idempotent: bool,
        timeout: float | None = None,
    ) -> _RespT:
        url = f"{self._server_url}/{procedure.lstrip('/')}"
        payload = request.SerializeToString()
        call_timeout = self._timeout if timeout is None else timeout
        deadline = (self._clock() + call_timeout) if call_timeout > 0 else None
        max_attempts = _MAX_READ_ATTEMPTS if idempotent else 1

        replayed_after_401 = False
        attempt = 0
        while True:
            attempt += 1
            req_timeout = (deadline - self._clock()) if deadline is not None else call_timeout
            if deadline is not None and req_timeout <= 0:
                raise UnavailableError(f"Timed out calling {procedure}", code="deadline_exceeded")

            jwt, generation = self._auth.get_token()
            headers = _build_headers(jwt, self._workspace)
            try:
                response = self._http.post(url, content=payload, headers=headers, timeout=req_timeout)
            except httpx.HTTPError as exc:
                if idempotent and attempt < max_attempts:
                    remaining = (deadline - self._clock()) if deadline is not None else None
                    if remaining is not None and remaining <= 0:
                        raise UnavailableError(
                            f"Transport error calling {procedure}: {type(exc).__name__}"
                        ) from exc
                    self._sleep(compute_retry_delay(attempt, max_delay=remaining))
                    continue
                raise UnavailableError(f"Transport error calling {procedure}: {type(exc).__name__}") from exc

            if response.status_code == 200:
                msg = response_cls()
                try:
                    msg.ParseFromString(response.content)
                except DecodeError as exc:
                    raise UnavailableError(
                        f"Malformed protobuf response calling {procedure}: {exc}"
                    ) from exc
                return msg

            err, connect_code = error_from_http_response(response.status_code, response.content)

            if connect_code == "unauthenticated" and self._auth.supports_refresh and not replayed_after_401:
                replayed_after_401 = True
                self._auth.force_refresh(generation)
                attempt -= 1
                continue

            retryable = (
                response.status_code in _RETRYABLE_HTTP_STATUSES
                or connect_code in _RETRYABLE_CONNECT_CODES
            )
            if idempotent and retryable and attempt < max_attempts:
                remaining = (deadline - self._clock()) if deadline is not None else None
                if remaining is not None and remaining <= 0:
                    raise err
                delay = compute_retry_delay(attempt, parse_retry_after(response), max_delay=remaining)
                self._sleep(delay)
                continue

            raise err

    def __repr__(self) -> str:
        return (
            f"SyncConnectTransport(server_url={self._server_url!r}, "
            f"workspace={self._workspace!r}, auth={self._auth!r})"
        )


class AsyncConnectTransport:
    """Asynchronous unary ConnectRPC client over httpx.AsyncClient."""

    def __init__(
        self,
        *,
        server_url: str,
        http_client: httpx.AsyncClient,
        token_provider: AsyncTokenProvider,
        workspace: str | None = None,
        timeout: float = 30.0,
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], Awaitable[None]] = asyncio.sleep,
    ) -> None:
        self._server_url = server_url.rstrip("/")
        self._http = http_client
        self._auth = token_provider
        self._workspace = workspace.strip() if workspace else None
        self._timeout = timeout
        self._clock = clock
        self._sleep = sleep

    async def unary(
        self,
        procedure: str,
        request: Message,
        response_cls: type[_RespT],
        *,
        idempotent: bool,
        timeout: float | None = None,
    ) -> _RespT:
        url = f"{self._server_url}/{procedure.lstrip('/')}"
        payload = request.SerializeToString()
        call_timeout = self._timeout if timeout is None else timeout
        deadline = (self._clock() + call_timeout) if call_timeout > 0 else None
        max_attempts = _MAX_READ_ATTEMPTS if idempotent else 1

        replayed_after_401 = False
        attempt = 0
        while True:
            attempt += 1
            req_timeout = (deadline - self._clock()) if deadline is not None else call_timeout
            if deadline is not None and req_timeout <= 0:
                raise UnavailableError(f"Timed out calling {procedure}", code="deadline_exceeded")

            jwt, generation = await self._auth.get_token()
            headers = _build_headers(jwt, self._workspace)
            try:
                response = await self._http.post(url, content=payload, headers=headers, timeout=req_timeout)
            except httpx.HTTPError as exc:
                if idempotent and attempt < max_attempts:
                    remaining = (deadline - self._clock()) if deadline is not None else None
                    if remaining is not None and remaining <= 0:
                        raise UnavailableError(
                            f"Transport error calling {procedure}: {type(exc).__name__}"
                        ) from exc
                    await self._sleep(compute_retry_delay(attempt, max_delay=remaining))
                    continue
                raise UnavailableError(f"Transport error calling {procedure}: {type(exc).__name__}") from exc

            if response.status_code == 200:
                msg = response_cls()
                try:
                    msg.ParseFromString(response.content)
                except DecodeError as exc:
                    raise UnavailableError(
                        f"Malformed protobuf response calling {procedure}: {exc}"
                    ) from exc
                return msg

            err, connect_code = error_from_http_response(response.status_code, response.content)

            if connect_code == "unauthenticated" and self._auth.supports_refresh and not replayed_after_401:
                replayed_after_401 = True
                await self._auth.force_refresh(generation)
                attempt -= 1
                continue

            retryable = (
                response.status_code in _RETRYABLE_HTTP_STATUSES
                or connect_code in _RETRYABLE_CONNECT_CODES
            )
            if idempotent and retryable and attempt < max_attempts:
                remaining = (deadline - self._clock()) if deadline is not None else None
                if remaining is not None and remaining <= 0:
                    raise err
                delay = compute_retry_delay(attempt, parse_retry_after(response), max_delay=remaining)
                await self._sleep(delay)
                continue

            raise err

    def __repr__(self) -> str:
        return (
            f"AsyncConnectTransport(server_url={self._server_url!r}, "
            f"workspace={self._workspace!r}, auth={self._auth!r})"
        )
