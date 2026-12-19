"""RunService control-plane resource clients (sync & async) with adaptive wait()."""

from __future__ import annotations

import asyncio
import time
from collections.abc import AsyncIterator, Awaitable, Callable, Iterator
from typing import Any, Literal

from enactr._convert import (
    action_from_proto,
    annotation_from_proto,
    dispatch_input_from_proto,
    run_from_proto,
    run_snapshot_from_proto,
)
from enactr.pagination import aiter_page_token, iter_page_token
from enactr.proto.enactr.v1 import run_pb2
from enactr.raw import AsyncRawRunService, RawRunService
from enactr.resources._wait import wait_async, wait_sync
from enactr.types import (
    Annotation,
    DispatchInputs,
    Run,
    RunAction,
    RunPage,
    RunSnapshot,
    validate_flow_ref,
    validate_run_number,
)

AnnotationStyle = Literal["info", "warning", "error", "success"]


class RunsResource:
    """Synchronous client for enactr.v1.RunService."""

    def __init__(
        self,
        raw: RawRunService,
        *,
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        self._raw = raw
        self._clock = clock
        self._sleep = sleep

    def create(
        self,
        flow_ref: str,
        *,
        ref: str = "",
        inputs: dict[str, str] | None = None,
        env: dict[str, str] | None = None,
        meta_data: dict[str, str] | None = None,
    ) -> Run:
        validate_flow_ref(flow_ref)
        req = run_pb2.CreateRunRequest(
            flow_ref=flow_ref, ref=ref, inputs=inputs or {}, env=env or {}, meta_data=meta_data or {}
        )
        return run_from_proto(self._raw.create_run(req).run)

    def get_dispatch_inputs(self, flow_ref: str, *, ref: str = "") -> DispatchInputs:
        validate_flow_ref(flow_ref)
        resp = self._raw.get_dispatch_inputs(run_pb2.GetDispatchInputsRequest(flow_ref=flow_ref, ref=ref))
        return DispatchInputs(
            ref=resp.ref,
            ref_type=resp.ref_type,
            sha=resp.sha,
            inputs=[dispatch_input_from_proto(i) for i in resp.inputs],
        )

    def get(self, flow_ref: str, run_number: int) -> RunSnapshot:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)
        resp = self._raw.get_run(run_pb2.GetRunRequest(flow_ref=flow_ref, run_number=run_number))
        return run_snapshot_from_proto(resp)

    def list(
        self,
        *,
        flow_ref: str = "",
        state: str = "",
        page_size: int = 50,
        page_token: str = "",
    ) -> RunPage:
        req = run_pb2.ListRunsRequest(
            flow_ref=flow_ref, state=state, page_size=page_size, page_token=page_token
        )
        resp = self._raw.list_runs(req)
        return RunPage(runs=[run_from_proto(r) for r in resp.runs], next_page_token=resp.next_page_token)

    def iter(
        self,
        *,
        flow_ref: str = "",
        state: str = "",
        page_size: int = 50,
    ) -> Iterator[Run]:
        def fetch(token: str) -> tuple[list[Run], str]:
            page = self.list(flow_ref=flow_ref, state=state, page_size=page_size, page_token=token)
            return page.runs, page.next_page_token

        return iter_page_token(fetch)

    def wait(
        self,
        flow_ref: str,
        run_number: int,
        *,
        timeout: float | None = None,
        poll_interval: float = 1.0,
        max_poll_interval: float = 5.0,
        stop_on_blocked: bool = False,
        on_update: Callable[[RunSnapshot], None] | None = None,
        on_blocked_action: Callable[[RunAction], None] | None = None,
    ) -> RunSnapshot:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)

        def fetch(call_timeout: float | None) -> RunSnapshot:
            resp = self._raw.get_run(
                run_pb2.GetRunRequest(flow_ref=flow_ref, run_number=run_number),
                timeout=call_timeout,
            )
            return run_snapshot_from_proto(resp)

        return wait_sync(
            fetch,
            run_label=f"{flow_ref}#{run_number}",
            timeout=timeout,
            poll_interval=poll_interval,
            max_poll_interval=max_poll_interval,
            stop_on_blocked=stop_on_blocked,
            on_update=on_update,
            on_blocked_action=on_blocked_action,
            clock=self._clock,
            sleep=self._sleep,
        )

    def cancel(self, flow_ref: str, run_number: int) -> Run:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)
        resp = self._raw.cancel_run(run_pb2.CancelRunRequest(flow_ref=flow_ref, run_number=run_number))
        return run_from_proto(resp.run)

    def retry(self, flow_ref: str, run_number: int, *, failed_only: bool = False) -> Run:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)
        req = run_pb2.RetryRunRequest(flow_ref=flow_ref, run_number=run_number, failed_only=failed_only)
        return run_from_proto(self._raw.retry_run(req).run)

    def approve(self, run_ref: str) -> Run:
        resp = self._raw.approve_run(run_pb2.ApproveRunRequest(run_ref=run_ref))
        return run_from_proto(resp.run)

    def unblock(self, action_id: str, *, fields: dict[str, str] | None = None) -> RunAction:
        resp = self._raw.unblock_action(run_pb2.UnblockActionRequest(action_id=action_id, fields=fields or {}))
        return action_from_proto(resp.action)

    def set_metadata(self, run_id: str, key: str, value: str) -> None:
        self._raw.set_meta_data(run_pb2.SetMetaDataRequest(run_id=run_id, key=key, value=value))

    def get_metadata(self, run_id: str, key: str) -> str:
        return self._raw.get_meta_data(run_pb2.GetMetaDataRequest(run_id=run_id, key=key)).value

    def annotate(
        self,
        run_id: str,
        style: AnnotationStyle,
        body: str,
        *,
        action_id: str = "",
    ) -> Annotation:
        req = run_pb2.CreateAnnotationRequest(run_id=run_id, action_id=action_id, style=style, body=body)
        return annotation_from_proto(self._raw.create_annotation(req).annotation)


class AsyncRunsResource:
    """Asynchronous client for enactr.v1.RunService."""

    def __init__(
        self,
        raw: AsyncRawRunService,
        *,
        clock: Callable[[], float] = time.monotonic,
        sleep: Callable[[float], Awaitable[None]] = asyncio.sleep,
    ) -> None:
        self._raw = raw
        self._clock = clock
        self._sleep = sleep

    async def create(
        self,
        flow_ref: str,
        *,
        ref: str = "",
        inputs: dict[str, str] | None = None,
        env: dict[str, str] | None = None,
        meta_data: dict[str, str] | None = None,
    ) -> Run:
        validate_flow_ref(flow_ref)
        req = run_pb2.CreateRunRequest(
            flow_ref=flow_ref, ref=ref, inputs=inputs or {}, env=env or {}, meta_data=meta_data or {}
        )
        return run_from_proto((await self._raw.create_run(req)).run)

    async def get_dispatch_inputs(self, flow_ref: str, *, ref: str = "") -> DispatchInputs:
        validate_flow_ref(flow_ref)
        resp = await self._raw.get_dispatch_inputs(
            run_pb2.GetDispatchInputsRequest(flow_ref=flow_ref, ref=ref)
        )
        return DispatchInputs(
            ref=resp.ref,
            ref_type=resp.ref_type,
            sha=resp.sha,
            inputs=[dispatch_input_from_proto(i) for i in resp.inputs],
        )

    async def get(self, flow_ref: str, run_number: int) -> RunSnapshot:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)
        resp = await self._raw.get_run(run_pb2.GetRunRequest(flow_ref=flow_ref, run_number=run_number))
        return run_snapshot_from_proto(resp)

    async def list(
        self,
        *,
        flow_ref: str = "",
        state: str = "",
        page_size: int = 50,
        page_token: str = "",
    ) -> RunPage:
        req = run_pb2.ListRunsRequest(
            flow_ref=flow_ref, state=state, page_size=page_size, page_token=page_token
        )
        resp = await self._raw.list_runs(req)
        return RunPage(runs=[run_from_proto(r) for r in resp.runs], next_page_token=resp.next_page_token)

    def iter(
        self,
        *,
        flow_ref: str = "",
        state: str = "",
        page_size: int = 50,
    ) -> AsyncIterator[Run]:
        async def fetch(token: str) -> tuple[list[Run], str]:
            page = await self.list(flow_ref=flow_ref, state=state, page_size=page_size, page_token=token)
            return page.runs, page.next_page_token

        return aiter_page_token(fetch)

    async def wait(
        self,
        flow_ref: str,
        run_number: int,
        *,
        timeout: float | None = None,
        poll_interval: float = 1.0,
        max_poll_interval: float = 5.0,
        stop_on_blocked: bool = False,
        on_update: Callable[[RunSnapshot], Any] | None = None,
        on_blocked_action: Callable[[RunAction], Any] | None = None,
    ) -> RunSnapshot:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)

        async def fetch(call_timeout: float | None) -> RunSnapshot:
            resp = await self._raw.get_run(
                run_pb2.GetRunRequest(flow_ref=flow_ref, run_number=run_number),
                timeout=call_timeout,
            )
            return run_snapshot_from_proto(resp)

        return await wait_async(
            fetch,
            run_label=f"{flow_ref}#{run_number}",
            timeout=timeout,
            poll_interval=poll_interval,
            max_poll_interval=max_poll_interval,
            stop_on_blocked=stop_on_blocked,
            on_update=on_update,
            on_blocked_action=on_blocked_action,
            clock=self._clock,
            sleep=self._sleep,
        )

    async def cancel(self, flow_ref: str, run_number: int) -> Run:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)
        resp = await self._raw.cancel_run(run_pb2.CancelRunRequest(flow_ref=flow_ref, run_number=run_number))
        return run_from_proto(resp.run)

    async def retry(self, flow_ref: str, run_number: int, *, failed_only: bool = False) -> Run:
        validate_flow_ref(flow_ref)
        validate_run_number(run_number)
        req = run_pb2.RetryRunRequest(flow_ref=flow_ref, run_number=run_number, failed_only=failed_only)
        return run_from_proto((await self._raw.retry_run(req)).run)

    async def approve(self, run_ref: str) -> Run:
        resp = await self._raw.approve_run(run_pb2.ApproveRunRequest(run_ref=run_ref))
        return run_from_proto(resp.run)

    async def unblock(self, action_id: str, *, fields: dict[str, str] | None = None) -> RunAction:
        resp = await self._raw.unblock_action(
            run_pb2.UnblockActionRequest(action_id=action_id, fields=fields or {})
        )
        return action_from_proto(resp.action)

    async def set_metadata(self, run_id: str, key: str, value: str) -> None:
        await self._raw.set_meta_data(run_pb2.SetMetaDataRequest(run_id=run_id, key=key, value=value))

    async def get_metadata(self, run_id: str, key: str) -> str:
        return (await self._raw.get_meta_data(run_pb2.GetMetaDataRequest(run_id=run_id, key=key))).value

    async def annotate(
        self,
        run_id: str,
        style: AnnotationStyle,
        body: str,
        *,
        action_id: str = "",
    ) -> Annotation:
        req = run_pb2.CreateAnnotationRequest(run_id=run_id, action_id=action_id, style=style, body=body)
        return annotation_from_proto((await self._raw.create_annotation(req)).annotation)
