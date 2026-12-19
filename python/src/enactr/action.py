"""In-pod ActionContext and AsyncActionContext using ENACTR_ACTION_TOKEN directly."""

from __future__ import annotations

import asyncio
import os
import time
from collections.abc import Awaitable, Callable, Mapping, Sequence
from types import TracebackType

import httpx

from enactr._action_env import ActionEnv, ActionEnvMixin
from enactr._convert import annotation_from_proto, metadata_from_proto, upload_actions_from_proto
from enactr.auth import (
    AsyncStaticTokenProvider,
    StaticTokenProvider,
    check_env_mutual_exclusion,
    normalize_and_validate_server_url,
)
from enactr.errors import ConfigError, FlowValidationError
from enactr.flow.actions import Action
from enactr.flow.serialize import actions_to_yaml
from enactr.flow.validate import validate_actions
from enactr.proto.enactr.runtime.v1 import action_context_pb2
from enactr.proto.enactr.v1 import metadata_pb2, run_pb2
from enactr.raw import (
    AsyncRawActionContextService,
    AsyncRawMetadataService,
    AsyncRawRunService,
    RawActionContextService,
    RawMetadataService,
    RawRunService,
)
from enactr.resources.runs import AnnotationStyle
from enactr.transport import AsyncConnectTransport, SyncConnectTransport
from enactr.types import (
    Annotation,
    Metadata,
    UploadActionsResult,
    validate_metadata_key,
    validate_metadata_value,
)


def _read_action_env_credentials(env: Mapping[str, str] | None) -> tuple[Mapping[str, str], str, str]:
    source = os.environ if env is None else env
    check_env_mutual_exclusion(source)
    server_url = (source.get("ENACTR_SERVER_URL") or source.get("ENACTR_URL") or "").strip()
    action_token = source.get("ENACTR_ACTION_TOKEN", "").strip()
    if not server_url:
        raise ConfigError("ENACTR_SERVER_URL (or ENACTR_URL) is not set")
    if not action_token:
        raise ConfigError("ENACTR_ACTION_TOKEN is not set")
    return source, server_url, action_token


def _prepare_actions_yaml(actions: Sequence[Action] | str) -> str:
    if isinstance(actions, str):
        if not actions.strip():
            raise FlowValidationError("actions YAML must not be empty")
        return actions
    validate_actions(actions)
    return actions_to_yaml(actions)


def _build_get_meta_req(flow_ref: str, key: str, scope: str | None) -> metadata_pb2.GetMetadataRequest:
    validate_metadata_key(key)
    req = metadata_pb2.GetMetadataRequest(flow_ref=flow_ref, key=key)
    if scope is not None:
        req.scope = scope
    return req


def _build_list_meta_req(flow_ref: str, scope: str | None) -> metadata_pb2.ListMetadataRequest:
    req = metadata_pb2.ListMetadataRequest(flow_ref=flow_ref)
    if scope is not None:
        req.scope = scope
    return req


class ActionContext(ActionEnvMixin):
    """Synchronous in-pod action context authenticated directly with ENACTR_ACTION_TOKEN."""

    def __init__(
        self,
        *,
        server_url: str,
        action_token: str,
        env: Mapping[str, str] | None = None,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.Client | None = None,
        _clock: Callable[[], float] = time.monotonic,
        _sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        normalized_url = normalize_and_validate_server_url(
            server_url, allow_insecure_http=allow_insecure_http
        )
        auth = StaticTokenProvider(action_token)
        action_env = ActionEnv.from_mapping(os.environ if env is None else env)
        self._server_url = normalized_url
        self._env = action_env
        self._auth = auth
        self._owns_http = http_client is None
        self._http = http_client if http_client is not None else httpx.Client(timeout=timeout)
        self._transport = SyncConnectTransport(
            server_url=normalized_url,
            http_client=self._http,
            token_provider=self._auth,
            timeout=timeout,
            clock=_clock,
            sleep=_sleep,
        )
        self._action_ctx = RawActionContextService(self._transport)
        self._runs = RawRunService(self._transport)
        self._metadata = RawMetadataService(self._transport)

    @classmethod
    def from_env(
        cls,
        *,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.Client | None = None,
        env: Mapping[str, str] | None = None,
    ) -> ActionContext:
        source, server_url, action_token = _read_action_env_credentials(env)
        return cls(
            server_url=server_url,
            action_token=action_token,
            env=source,
            timeout=timeout,
            allow_insecure_http=allow_insecure_http,
            http_client=http_client,
        )

    def upload_actions(self, actions: Sequence[Action] | str) -> UploadActionsResult:
        req = action_context_pb2.UploadActionsRequest(
            run_id=self.run_id, action_id=self.action_id, actions_yaml=_prepare_actions_yaml(actions)
        )
        return upload_actions_from_proto(self._action_ctx.upload_actions(req))

    def set_run_metadata(self, key: str, value: str) -> None:
        self._runs.set_meta_data(run_pb2.SetMetaDataRequest(run_id=self.run_id, key=key, value=value))

    def get_run_metadata(self, key: str) -> str:
        return self._runs.get_meta_data(run_pb2.GetMetaDataRequest(run_id=self.run_id, key=key)).value

    def set_flow_metadata(self, key: str, value: str) -> Metadata:
        validate_metadata_key(key)
        validate_metadata_value(value)
        resp = self._action_ctx.set_metadata(action_context_pb2.SetMetadataRequest(key=key, value=value))
        return metadata_from_proto(resp.metadata)

    def get_flow_metadata(self, key: str, *, flow_ref: str = "", scope: str | None = None) -> Metadata:
        resp = self._metadata.get_metadata(_build_get_meta_req(flow_ref, key, scope))
        return metadata_from_proto(resp.metadata)

    def list_flow_metadata(self, *, flow_ref: str = "", scope: str | None = None) -> list[Metadata]:
        resp = self._metadata.list_metadata(_build_list_meta_req(flow_ref, scope))
        return [metadata_from_proto(m) for m in resp.metadata]

    def annotate(self, style: AnnotationStyle, body: str, *, run_level: bool = False) -> Annotation:
        req = run_pb2.CreateAnnotationRequest(
            run_id=self.run_id, action_id="" if run_level else self.action_id, style=style, body=body
        )
        return annotation_from_proto(self._runs.create_annotation(req).annotation)

    def close(self) -> None:
        if self._owns_http:
            self._http.close()

    def __enter__(self) -> ActionContext:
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
            f"ActionContext(server_url={self._server_url!r}, "
            f"run_id={self.run_id!r}, action_id={self.action_id!r}, auth={self._auth!r})"
        )

    def __str__(self) -> str:
        return repr(self)


class AsyncActionContext(ActionEnvMixin):
    """Asynchronous in-pod action context authenticated directly with ENACTR_ACTION_TOKEN."""

    def __init__(
        self,
        *,
        server_url: str,
        action_token: str,
        env: Mapping[str, str] | None = None,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.AsyncClient | None = None,
        _clock: Callable[[], float] = time.monotonic,
        _sleep: Callable[[float], Awaitable[None]] = asyncio.sleep,
    ) -> None:
        normalized_url = normalize_and_validate_server_url(
            server_url, allow_insecure_http=allow_insecure_http
        )
        auth = AsyncStaticTokenProvider(action_token)
        action_env = ActionEnv.from_mapping(os.environ if env is None else env)
        self._server_url = normalized_url
        self._env = action_env
        self._auth = auth
        self._owns_http = http_client is None
        self._http = http_client if http_client is not None else httpx.AsyncClient(timeout=timeout)
        self._transport = AsyncConnectTransport(
            server_url=normalized_url,
            http_client=self._http,
            token_provider=self._auth,
            timeout=timeout,
            clock=_clock,
            sleep=_sleep,
        )
        self._action_ctx = AsyncRawActionContextService(self._transport)
        self._runs = AsyncRawRunService(self._transport)
        self._metadata = AsyncRawMetadataService(self._transport)

    @classmethod
    def from_env(
        cls,
        *,
        timeout: float = 30.0,
        allow_insecure_http: bool = False,
        http_client: httpx.AsyncClient | None = None,
        env: Mapping[str, str] | None = None,
    ) -> AsyncActionContext:
        source, server_url, action_token = _read_action_env_credentials(env)
        return cls(
            server_url=server_url,
            action_token=action_token,
            env=source,
            timeout=timeout,
            allow_insecure_http=allow_insecure_http,
            http_client=http_client,
        )

    async def upload_actions(self, actions: Sequence[Action] | str) -> UploadActionsResult:
        req = action_context_pb2.UploadActionsRequest(
            run_id=self.run_id, action_id=self.action_id, actions_yaml=_prepare_actions_yaml(actions)
        )
        return upload_actions_from_proto(await self._action_ctx.upload_actions(req))

    async def set_run_metadata(self, key: str, value: str) -> None:
        await self._runs.set_meta_data(run_pb2.SetMetaDataRequest(run_id=self.run_id, key=key, value=value))

    async def get_run_metadata(self, key: str) -> str:
        resp = await self._runs.get_meta_data(run_pb2.GetMetaDataRequest(run_id=self.run_id, key=key))
        return resp.value

    async def set_flow_metadata(self, key: str, value: str) -> Metadata:
        validate_metadata_key(key)
        validate_metadata_value(value)
        resp = await self._action_ctx.set_metadata(
            action_context_pb2.SetMetadataRequest(key=key, value=value)
        )
        return metadata_from_proto(resp.metadata)

    async def get_flow_metadata(
        self, key: str, *, flow_ref: str = "", scope: str | None = None
    ) -> Metadata:
        resp = await self._metadata.get_metadata(_build_get_meta_req(flow_ref, key, scope))
        return metadata_from_proto(resp.metadata)

    async def list_flow_metadata(self, *, flow_ref: str = "", scope: str | None = None) -> list[Metadata]:
        resp = await self._metadata.list_metadata(_build_list_meta_req(flow_ref, scope))
        return [metadata_from_proto(m) for m in resp.metadata]

    async def annotate(
        self, style: AnnotationStyle, body: str, *, run_level: bool = False
    ) -> Annotation:
        req = run_pb2.CreateAnnotationRequest(
            run_id=self.run_id, action_id="" if run_level else self.action_id, style=style, body=body
        )
        return annotation_from_proto((await self._runs.create_annotation(req)).annotation)

    async def aclose(self) -> None:
        if self._owns_http:
            await self._http.aclose()

    async def __aenter__(self) -> AsyncActionContext:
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
            f"AsyncActionContext(server_url={self._server_url!r}, "
            f"run_id={self.run_id!r}, action_id={self.action_id!r}, auth={self._auth!r})"
        )

    def __str__(self) -> str:
        return repr(self)
