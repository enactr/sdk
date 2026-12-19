"""Top-level synchronous (EnactrClient) and asynchronous (AsyncEnactrClient) control-plane clients."""

from __future__ import annotations

import asyncio
import os
import time
from collections.abc import Awaitable, Callable, Mapping
from types import TracebackType

import httpx

from enactr.auth import (
    AsyncTokenManager,
    TokenManager,
    check_env_mutual_exclusion,
    normalize_and_validate_server_url,
)
from enactr.errors import ConfigError
from enactr.raw import AsyncRawServices, RawServices
from enactr.resources import (
    AsyncFlowsResource,
    AsyncMetadataResource,
    AsyncRunsResource,
    AsyncSecretsResource,
    AsyncVariablesResource,
    FlowsResource,
    MetadataResource,
    RunsResource,
    SecretsResource,
    VariablesResource,
)
from enactr.transport import AsyncConnectTransport, SyncConnectTransport


class EnactrClient:
    """Synchronous Enactr control-plane API client over 100% unary ConnectRPC."""

    def __init__(
        self,
        *,
        server_url: str,
        api_token: str,
        workspace: str | None = None,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.Client | None = None,
        _clock: Callable[[], float] = time.monotonic,
        _sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        normalized_url = normalize_and_validate_server_url(
            server_url, allow_insecure_http=allow_insecure_http
        )
        cleaned_token = api_token.strip()
        if not cleaned_token:
            raise ConfigError("api_token must not be empty")
        self._server_url = normalized_url
        self._workspace = workspace.strip() if workspace and workspace.strip() else None
        self._owns_http = http_client is None
        self._http = http_client if http_client is not None else httpx.Client(timeout=timeout)
        self._auth = TokenManager(
            server_url=normalized_url,
            api_token=cleaned_token,
            http_client=self._http,
            timeout=timeout,
            clock=_clock,
            sleep=_sleep,
        )
        self._transport = SyncConnectTransport(
            server_url=normalized_url,
            http_client=self._http,
            token_provider=self._auth,
            workspace=self._workspace,
            timeout=timeout,
            clock=_clock,
            sleep=_sleep,
        )
        self.raw = RawServices(self._transport)
        self.flows = FlowsResource(self.raw.flow)
        self.runs = RunsResource(self.raw.run, clock=_clock, sleep=_sleep)
        self.metadata = MetadataResource(self.raw.metadata)
        self.secrets = SecretsResource(self.raw.secret)
        self.variables = VariablesResource(self.raw.variable)

    @classmethod
    def from_env(
        cls,
        *,
        workspace: str | None = None,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.Client | None = None,
        env: Mapping[str, str] | None = None,
    ) -> EnactrClient:
        """
        Read ENACTR_SERVER_URL, ENACTR_TOKEN, and optional ENACTR_WORKSPACE.
        Raises ConfigError if ENACTR_ACTION_TOKEN is also set.
        """
        source = os.environ if env is None else env
        check_env_mutual_exclusion(source)

        server_url = source.get("ENACTR_SERVER_URL", "").strip()
        api_token = source.get("ENACTR_TOKEN", "").strip()
        if not server_url:
            raise ConfigError("ENACTR_SERVER_URL is not set")
        if not api_token:
            raise ConfigError("ENACTR_TOKEN is not set")

        resolved_workspace = workspace if workspace is not None else source.get("ENACTR_WORKSPACE")
        return cls(
            server_url=server_url,
            api_token=api_token,
            workspace=resolved_workspace,
            timeout=timeout,
            allow_insecure_http=allow_insecure_http,
            http_client=http_client,
        )

    def with_workspace(self, workspace: str | None) -> EnactrClient:
        """Return an immutable shallow clone targeting a different workspace guard, sharing HTTP pool and auth cache."""
        clone = object.__new__(EnactrClient)
        clone._server_url = self._server_url
        clone._workspace = workspace.strip() if workspace and workspace.strip() else None
        clone._owns_http = False
        clone._http = self._http
        clone._auth = self._auth
        clone._transport = SyncConnectTransport(
            server_url=self._server_url,
            http_client=self._http,
            token_provider=self._auth,
            workspace=clone._workspace,
            timeout=self._transport._timeout,
            clock=self._transport._clock,
            sleep=self._transport._sleep,
        )
        clone.raw = RawServices(clone._transport)
        clone.flows = FlowsResource(clone.raw.flow)
        clone.runs = RunsResource(clone.raw.run, clock=self.runs._clock, sleep=self.runs._sleep)
        clone.metadata = MetadataResource(clone.raw.metadata)
        clone.secrets = SecretsResource(clone.raw.secret)
        clone.variables = VariablesResource(clone.raw.variable)
        return clone

    def close(self) -> None:
        if self._owns_http:
            self._http.close()

    def __enter__(self) -> EnactrClient:
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        self.close()

    def __repr__(self) -> str:
        return (
            f"EnactrClient(server_url={self._server_url!r}, "
            f"workspace={self._workspace!r}, auth={self._auth!r})"
        )

    def __str__(self) -> str:
        return repr(self)


class AsyncEnactrClient:
    """Asynchronous Enactr control-plane API client over 100% unary ConnectRPC."""

    def __init__(
        self,
        *,
        server_url: str,
        api_token: str,
        workspace: str | None = None,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.AsyncClient | None = None,
        _clock: Callable[[], float] = time.monotonic,
        _sleep: Callable[[float], Awaitable[None]] = asyncio.sleep,
    ) -> None:
        normalized_url = normalize_and_validate_server_url(
            server_url, allow_insecure_http=allow_insecure_http
        )
        cleaned_token = api_token.strip()
        if not cleaned_token:
            raise ConfigError("api_token must not be empty")
        self._server_url = normalized_url
        self._workspace = workspace.strip() if workspace and workspace.strip() else None
        self._owns_http = http_client is None
        self._http = http_client if http_client is not None else httpx.AsyncClient(timeout=timeout)
        self._auth = AsyncTokenManager(
            server_url=normalized_url,
            api_token=cleaned_token,
            http_client=self._http,
            timeout=timeout,
            clock=_clock,
            sleep=_sleep,
        )
        self._transport = AsyncConnectTransport(
            server_url=normalized_url,
            http_client=self._http,
            token_provider=self._auth,
            workspace=self._workspace,
            timeout=timeout,
            clock=_clock,
            sleep=_sleep,
        )
        self.raw = AsyncRawServices(self._transport)
        self.flows = AsyncFlowsResource(self.raw.flow)
        self.runs = AsyncRunsResource(self.raw.run, clock=_clock, sleep=_sleep)
        self.metadata = AsyncMetadataResource(self.raw.metadata)
        self.secrets = AsyncSecretsResource(self.raw.secret)
        self.variables = AsyncVariablesResource(self.raw.variable)

    @classmethod
    def from_env(
        cls,
        *,
        workspace: str | None = None,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.AsyncClient | None = None,
        env: Mapping[str, str] | None = None,
    ) -> AsyncEnactrClient:
        """
        Read ENACTR_SERVER_URL, ENACTR_TOKEN, and optional ENACTR_WORKSPACE.
        Raises ConfigError if ENACTR_ACTION_TOKEN is also set.
        """
        source = os.environ if env is None else env
        check_env_mutual_exclusion(source)

        server_url = source.get("ENACTR_SERVER_URL", "").strip()
        api_token = source.get("ENACTR_TOKEN", "").strip()
        if not server_url:
            raise ConfigError("ENACTR_SERVER_URL is not set")
        if not api_token:
            raise ConfigError("ENACTR_TOKEN is not set")

        resolved_workspace = workspace if workspace is not None else source.get("ENACTR_WORKSPACE")
        return cls(
            server_url=server_url,
            api_token=api_token,
            workspace=resolved_workspace,
            timeout=timeout,
            allow_insecure_http=allow_insecure_http,
            http_client=http_client,
        )

    def with_workspace(self, workspace: str | None) -> AsyncEnactrClient:
        """Return an immutable shallow clone targeting a different workspace guard, sharing HTTP pool and auth cache."""
        clone = object.__new__(AsyncEnactrClient)
        clone._server_url = self._server_url
        clone._workspace = workspace.strip() if workspace and workspace.strip() else None
        clone._owns_http = False
        clone._http = self._http
        clone._auth = self._auth
        clone._transport = AsyncConnectTransport(
            server_url=self._server_url,
            http_client=self._http,
            token_provider=self._auth,
            workspace=clone._workspace,
            timeout=self._transport._timeout,
            clock=self._transport._clock,
            sleep=self._transport._sleep,
        )
        clone.raw = AsyncRawServices(clone._transport)
        clone.flows = AsyncFlowsResource(clone.raw.flow)
        clone.runs = AsyncRunsResource(clone.raw.run, clock=self.runs._clock, sleep=self.runs._sleep)
        clone.metadata = AsyncMetadataResource(clone.raw.metadata)
        clone.secrets = AsyncSecretsResource(clone.raw.secret)
        clone.variables = AsyncVariablesResource(clone.raw.variable)
        return clone

    async def aclose(self) -> None:
        if self._owns_http:
            await self._http.aclose()

    async def __aenter__(self) -> AsyncEnactrClient:
        return self

    async def __aexit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        await self.aclose()

    def __repr__(self) -> str:
        return (
            f"AsyncEnactrClient(server_url={self._server_url!r}, "
            f"workspace={self._workspace!r}, auth={self._auth!r})"
        )

    def __str__(self) -> str:
        return repr(self)
