"""FlowService control-plane resource clients (sync & async)."""

from __future__ import annotations

from collections.abc import AsyncIterator, Iterator, Sequence

from enactr._convert import flow_from_proto
from enactr.flow.serialize import Flow
from enactr.pagination import aiter_page_token, iter_page_token
from enactr.proto.enactr.v1 import flow_pb2
from enactr.raw import AsyncRawFlowService, RawFlowService
from enactr.types import (
    FlowHealth,
    FlowInfo,
    FlowPage,
    FlowSort,
    FlowSource,
    PutFlowResult,
    validate_flow_ref,
)


def _build_list_flows_request(
    *,
    page_size: int,
    page_token: str,
    query: str,
    health: Sequence[FlowHealth] | None,
    idle_days: int,
    sort: FlowSort,
    repository_ref: str,
) -> flow_pb2.ListFlowsRequest:
    return flow_pb2.ListFlowsRequest(
        page_size=page_size,
        page_token=page_token,
        query=query,
        health=[int(h) for h in health] if health else [],
        idle_days=idle_days,
        sort=int(sort),
        repository_ref=repository_ref,
    )


def _prepare_flow_content(definition: Flow | str) -> str:
    if isinstance(definition, Flow):
        definition.validate()
        return definition.to_yaml()
    return definition


class FlowsResource:
    """Synchronous client for enactr.v1.FlowService."""

    def __init__(self, raw: RawFlowService) -> None:
        self._raw = raw

    def get(self, flow_ref: str) -> FlowInfo:
        validate_flow_ref(flow_ref)
        resp = self._raw.get_flow(flow_pb2.GetFlowRequest(flow_ref=flow_ref))
        return flow_from_proto(resp.flow)

    def list(
        self,
        *,
        page_size: int = 50,
        page_token: str = "",
        query: str = "",
        health: Sequence[FlowHealth] | None = None,
        idle_days: int = 0,
        sort: FlowSort = FlowSort.NAME,
        repository_ref: str = "",
    ) -> FlowPage:
        req = _build_list_flows_request(
            page_size=page_size,
            page_token=page_token,
            query=query,
            health=health,
            idle_days=idle_days,
            sort=sort,
            repository_ref=repository_ref,
        )
        resp = self._raw.list_flows(req)
        return FlowPage(
            flows=[flow_from_proto(f) for f in resp.flows],
            next_page_token=resp.next_page_token,
            total_count=resp.total_count,
        )

    def iter(
        self,
        *,
        query: str = "",
        health: Sequence[FlowHealth] | None = None,
        idle_days: int = 0,
        sort: FlowSort = FlowSort.NAME,
        repository_ref: str = "",
        page_size: int = 50,
    ) -> Iterator[FlowInfo]:
        def fetch(token: str) -> tuple[list[FlowInfo], str]:
            page = self.list(
                page_size=page_size,
                page_token=token,
                query=query,
                health=health,
                idle_days=idle_days,
                sort=sort,
                repository_ref=repository_ref,
            )
            return page.flows, page.next_page_token

        return iter_page_token(fetch)

    def put(self, flow_ref: str, definition: Flow | str) -> PutFlowResult:
        validate_flow_ref(flow_ref)
        content = _prepare_flow_content(definition)
        resp = self._raw.put_flow(flow_pb2.PutFlowRequest(flow_ref=flow_ref, content=content))
        return PutFlowResult(flow=flow_from_proto(resp.flow), sha=resp.sha)

    def get_source(self, flow_ref: str) -> FlowSource:
        validate_flow_ref(flow_ref)
        resp = self._raw.get_flow_source(flow_pb2.GetFlowSourceRequest(flow_ref=flow_ref))
        return FlowSource(content=resp.content, sha=resp.sha)

    def delete(self, flow_ref: str) -> None:
        validate_flow_ref(flow_ref)
        self._raw.delete_flow(flow_pb2.DeleteFlowRequest(flow_ref=flow_ref))

    def disable(self, flow_ref: str, *, reason: str = "") -> FlowInfo:
        validate_flow_ref(flow_ref)
        resp = self._raw.disable_flow(flow_pb2.DisableFlowRequest(flow_ref=flow_ref, reason=reason))
        return flow_from_proto(resp.flow)

    def enable(self, flow_ref: str) -> FlowInfo:
        validate_flow_ref(flow_ref)
        resp = self._raw.enable_flow(flow_pb2.EnableFlowRequest(flow_ref=flow_ref))
        return flow_from_proto(resp.flow)


class AsyncFlowsResource:
    """Asynchronous client for enactr.v1.FlowService."""

    def __init__(self, raw: AsyncRawFlowService) -> None:
        self._raw = raw

    async def get(self, flow_ref: str) -> FlowInfo:
        validate_flow_ref(flow_ref)
        resp = await self._raw.get_flow(flow_pb2.GetFlowRequest(flow_ref=flow_ref))
        return flow_from_proto(resp.flow)

    async def list(
        self,
        *,
        page_size: int = 50,
        page_token: str = "",
        query: str = "",
        health: Sequence[FlowHealth] | None = None,
        idle_days: int = 0,
        sort: FlowSort = FlowSort.NAME,
        repository_ref: str = "",
    ) -> FlowPage:
        req = _build_list_flows_request(
            page_size=page_size,
            page_token=page_token,
            query=query,
            health=health,
            idle_days=idle_days,
            sort=sort,
            repository_ref=repository_ref,
        )
        resp = await self._raw.list_flows(req)
        return FlowPage(
            flows=[flow_from_proto(f) for f in resp.flows],
            next_page_token=resp.next_page_token,
            total_count=resp.total_count,
        )

    def iter(
        self,
        *,
        query: str = "",
        health: Sequence[FlowHealth] | None = None,
        idle_days: int = 0,
        sort: FlowSort = FlowSort.NAME,
        repository_ref: str = "",
        page_size: int = 50,
    ) -> AsyncIterator[FlowInfo]:
        async def fetch(token: str) -> tuple[list[FlowInfo], str]:
            page = await self.list(
                page_size=page_size,
                page_token=token,
                query=query,
                health=health,
                idle_days=idle_days,
                sort=sort,
                repository_ref=repository_ref,
            )
            return page.flows, page.next_page_token

        return aiter_page_token(fetch)

    async def put(self, flow_ref: str, definition: Flow | str) -> PutFlowResult:
        validate_flow_ref(flow_ref)
        content = _prepare_flow_content(definition)
        resp = await self._raw.put_flow(flow_pb2.PutFlowRequest(flow_ref=flow_ref, content=content))
        return PutFlowResult(flow=flow_from_proto(resp.flow), sha=resp.sha)

    async def get_source(self, flow_ref: str) -> FlowSource:
        validate_flow_ref(flow_ref)
        resp = await self._raw.get_flow_source(flow_pb2.GetFlowSourceRequest(flow_ref=flow_ref))
        return FlowSource(content=resp.content, sha=resp.sha)

    async def delete(self, flow_ref: str) -> None:
        validate_flow_ref(flow_ref)
        await self._raw.delete_flow(flow_pb2.DeleteFlowRequest(flow_ref=flow_ref))

    async def disable(self, flow_ref: str, *, reason: str = "") -> FlowInfo:
        validate_flow_ref(flow_ref)
        resp = await self._raw.disable_flow(
            flow_pb2.DisableFlowRequest(flow_ref=flow_ref, reason=reason)
        )
        return flow_from_proto(resp.flow)

    async def enable(self, flow_ref: str) -> FlowInfo:
        validate_flow_ref(flow_ref)
        resp = await self._raw.enable_flow(flow_pb2.EnableFlowRequest(flow_ref=flow_ref))
        return flow_from_proto(resp.flow)
