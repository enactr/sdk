"""Comprehensive wire-level contract tests for sync & async Enactr clients and ActionContext.

Exercises real Connect binary protobuf framing, JSON /auth/token exchange, singleflight locking,
idempotent-only retries, Retry-After handling, error mapping, secret redaction, lazy pagination,
adaptive runs.wait(), all service round-trips, real loopback TCP sockets, and zero-network
enactr.flow imports.
"""

from __future__ import annotations

import asyncio
import inspect
import json
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
from email.utils import format_datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any

import httpx
import pytest
from google.protobuf.message import Message
from google.protobuf.timestamp_pb2 import Timestamp as ProtoTimestamp

from enactr import (
    ActionContext,
    AsyncActionContext,
    AsyncEnactrClient,
    ConfigError,
    EnactrClient,
    EnactrError,
    FailedPreconditionError,
    FlowHealth,
    FlowSort,
    InvalidArgumentError,
    NotFoundError,
    PermissionDeniedError,
    ResourceExhaustedError,
    UnauthenticatedError,
    UnavailableError,
)
from enactr.auth import USER_AGENT
from enactr.flow import CommandAction, Flow
from enactr.pagination import aiter_before_id, aiter_page_token, iter_before_id, iter_page_token
from enactr.proto.enactr.runtime.v1 import action_context_pb2
from enactr.proto.enactr.v1 import (
    flow_pb2,
    metadata_pb2,
    run_pb2,
    secret_pb2,
    variable_pb2,
)
from enactr.resources._wait import next_poll_delay

SERVER_URL = "https://api.enactr.test"
RAW_API_TOKEN = "en_api_wire_super_secret_token_999"
RAW_ACTION_TOKEN = "eyJhbGciOiJFUzI1NiJ9.wire_action_token_secret.sig"
RAW_SECRET_VALUE = "SUPER_SECRET_DB_PASSWORD_DO_NOT_LEAK"


def _proto_resp(msg: Message, status: int = 200, headers: dict[str, str] | None = None) -> httpx.Response:
    hdrs = {"Content-Type": "application/proto"}
    if headers:
        hdrs.update(headers)
    return httpx.Response(status, content=msg.SerializeToString(), headers=hdrs)


def _connect_err(
    status: int,
    code: str,
    message: str,
    headers: dict[str, str] | None = None,
) -> httpx.Response:
    body = json.dumps({"code": code, "message": message}).encode("utf-8")
    hdrs = {"Content-Type": "application/json"}
    if headers:
        hdrs.update(headers)
    return httpx.Response(status, content=body, headers=hdrs)


def _auth_ok(jwt: str, expires_in: int = 900) -> httpx.Response:
    return httpx.Response(
        200,
        json={"access_token": jwt, "expires_in": expires_in},
        headers={"Content-Type": "application/json"},
    )


def _ts(seconds: int) -> ProtoTimestamp:
    return ProtoTimestamp(seconds=seconds)


def _mk_flow(flow_id: str = "flow-1", flow_ref: str = "enactr://ops/deploy") -> flow_pb2.Flow:
    return flow_pb2.Flow(
        id=flow_id,
        workspace_id="ws-1",
        flow_ref=flow_ref,
        display_name="Deploy",
        state="active",
        health=flow_pb2.FLOW_HEALTH_PASSING,
        created_at=_ts(1_700_000_000),
    )


def _mk_run(
    run_id: str = "run-1",
    number: int = 1,
    state: str = "succeeded",
    is_terminal: bool = True,
) -> run_pb2.Run:
    return run_pb2.Run(
        id=run_id,
        flow_id="flow-1",
        number=number,
        attempt=1,
        state=state,
        is_terminal=is_terminal,
        ref="refs/heads/main",
        created_at=_ts(1_700_000_000),
    )


def _mk_action(action_id: str = "act-1", key: str = "step-1", state: str = "succeeded") -> run_pb2.Action:
    return run_pb2.Action(
        id=action_id,
        run_id="run-1",
        key=key,
        label="Step 1",
        action_type="command",
        state=state,
        is_terminal=state in {"succeeded", "failed", "canceled"},
    )


def _mk_snapshot(
    state: str,
    *,
    is_terminal: bool,
    actions: list[run_pb2.Action] | None = None,
) -> run_pb2.GetRunResponse:
    entries = [
        run_pb2.ActionGraphEntry(
            kind=run_pb2.ACTION_GRAPH_ENTRY_KIND_ACTION,
            level=0,
            action=a,
        )
        for a in (actions or [])
    ]
    return run_pb2.GetRunResponse(
        run=_mk_run(state=state, is_terminal=is_terminal),
        graph=run_pb2.ActionGraph(entries=entries),
    )


# ---------------------------------------------------------------------------
# 1. Auth & Singleflight (Sync + Async)
# ---------------------------------------------------------------------------


def test_sync_singleflight_20_threads_and_proactive_and_reactive_refresh() -> None:
    lock = threading.Lock()
    auth_calls = 0
    rpc_tokens: list[str] = []
    jwt_seq = 0
    reject_first_rpc_jwt = False
    now = [1000.0]

    def handler(request: httpx.Request) -> httpx.Response:
        nonlocal auth_calls, jwt_seq, reject_first_rpc_jwt
        if request.url.path == "/auth/token":
            time.sleep(0.02)
            with lock:
                auth_calls += 1
                jwt_seq += 1
                jwt = f"jwt-gen-{jwt_seq}"
            body = json.loads(request.content.decode("utf-8"))
            assert body == {"token": RAW_API_TOKEN}
            return _auth_ok(jwt, expires_in=900)

        assert request.url.path == "/enactr.v1.FlowService/GetFlow"
        auth_hdr = request.headers["authorization"]
        with lock:
            rpc_tokens.append(auth_hdr)
            if reject_first_rpc_jwt and auth_hdr == "Bearer jwt-gen-2":
                reject_first_rpc_jwt = False
                return _connect_err(401, "unauthenticated", "jwt revoked")
        return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow()))

    http_client = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(
        server_url=SERVER_URL,
        api_token=RAW_API_TOKEN,
        http_client=http_client,
        _clock=lambda: now[0],
        _sleep=lambda _: None,
    ) as client:
        # Cold cache: 20 concurrent threads trigger exactly 1 POST /auth/token
        with ThreadPoolExecutor(max_workers=20) as pool:
            results = list(pool.map(lambda _: client.flows.get("enactr://ops/deploy"), range(20)))
        assert len(results) == 20
        assert auth_calls == 1
        assert all(tok == "Bearer jwt-gen-1" for tok in rpc_tokens)

        # Advance to T - 120s (1000 + 780 = 1780) -> proactive refresh triggers once
        now[0] = 1780.0
        client.flows.get("enactr://ops/deploy")
        client.flows.get("enactr://ops/deploy")
        assert auth_calls == 2
        assert rpc_tokens[-2:] == ["Bearer jwt-gen-2", "Bearer jwt-gen-2"]

        # Reactive 401 unauthenticated triggers exactly 1 refresh + replay
        reject_first_rpc_jwt = True
        res = client.flows.get("enactr://ops/deploy")
        assert res.id == "flow-1"
        assert auth_calls == 3
        assert rpc_tokens[-2:] == ["Bearer jwt-gen-2", "Bearer jwt-gen-3"]

        # Concurrent get_token() + force_refresh() never produces torn (token, generation) pairs
        errors: list[Exception] = []

        def reader() -> None:
            try:
                for _ in range(50):
                    tok, gen = client._auth.get_token()
                    assert tok.expose() == f"jwt-gen-{gen}", f"Torn read: {tok.expose()} vs gen {gen}"
            except Exception as exc:
                errors.append(exc)

        def refresher() -> None:
            try:
                for _ in range(10):
                    _, gen = client._auth.get_token()
                    tok, new_gen = client._auth.force_refresh(gen)
                    assert tok.expose() == f"jwt-gen-{new_gen}"
            except Exception as exc:
                errors.append(exc)

        threads = [threading.Thread(target=reader) for _ in range(6)] + [
            threading.Thread(target=refresher) for _ in range(2)
        ]
        for t in threads:
            t.start()
        for t in threads:
            t.join(timeout=5.0)
        assert not errors
    http_client.close()


async def test_async_singleflight_20_tasks_and_proactive_and_reactive_refresh() -> None:
    auth_calls = 0
    rpc_tokens: list[str] = []
    jwt_seq = 0
    reject_jwt_2 = False
    now = [1000.0]

    async def handler(request: httpx.Request) -> httpx.Response:
        nonlocal auth_calls, jwt_seq, reject_jwt_2
        if request.url.path == "/auth/token":
            await asyncio.sleep(0.02)
            auth_calls += 1
            jwt_seq += 1
            return _auth_ok(f"ajwt-gen-{jwt_seq}", expires_in=900)

        assert request.url.path == "/enactr.v1.FlowService/GetFlow"
        auth_hdr = request.headers["authorization"]
        rpc_tokens.append(auth_hdr)
        if reject_jwt_2 and auth_hdr == "Bearer ajwt-gen-2":
            reject_jwt_2 = False
            return _connect_err(401, "unauthenticated", "jwt expired")
        return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow()))

    async def noop_sleep(_: float) -> None:
        return None

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as http_client:
        async with AsyncEnactrClient(
            server_url=SERVER_URL,
            api_token=RAW_API_TOKEN,
            http_client=http_client,
            _clock=lambda: now[0],
            _sleep=noop_sleep,
        ) as client:
            results = await asyncio.gather(
                *(client.flows.get("enactr://ops/deploy") for _ in range(20))
            )
            assert len(results) == 20
            assert auth_calls == 1
            assert all(tok == "Bearer ajwt-gen-1" for tok in rpc_tokens)

            # Proactive refresh at T - 120s
            now[0] = 1780.0
            await client.flows.get("enactr://ops/deploy")
            await client.flows.get("enactr://ops/deploy")
            assert auth_calls == 2
            assert rpc_tokens[-2:] == ["Bearer ajwt-gen-2", "Bearer ajwt-gen-2"]

            # Reactive 401 -> 1 refresh + replay
            reject_jwt_2 = True
            res = await client.flows.get("enactr://ops/deploy")
            assert res.id == "flow-1"
            assert auth_calls == 3
            assert rpc_tokens[-2:] == ["Bearer ajwt-gen-2", "Bearer ajwt-gen-3"]


@pytest.mark.parametrize(("status", "exc_cls"), [(401, UnauthenticatedError), (403, PermissionDeniedError)])
async def test_auth_401_403_no_retry_and_clears_stale_cached_jwt(
    status: int, exc_cls: type[EnactrError]
) -> None:
    # Sync
    auth_calls = 0
    phase = "initial"

    def sync_handler(request: httpx.Request) -> httpx.Response:
        nonlocal auth_calls
        if request.url.path == "/auth/token":
            auth_calls += 1
            if phase == "initial":
                return _auth_ok("jwt-initial", expires_in=900)
            if phase == "revoke":
                return httpx.Response(status, json={"error": "revoked"})
            return _auth_ok("jwt-recovered", expires_in=900)
        if request.headers["authorization"] == "Bearer jwt-initial" and phase != "initial":
            return _connect_err(401, "unauthenticated", "stale jwt")
        return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow()))

    http_s = httpx.Client(transport=httpx.MockTransport(sync_handler))
    with EnactrClient(
        server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_s, _sleep=lambda _: None
    ) as client:
        client.flows.get("enactr://ops/deploy")
        assert auth_calls == 1

        # Token revoked: RPC returns 401 -> force_refresh gets 401/403 -> fails immediately & clears cache
        phase = "revoke"
        with pytest.raises(exc_cls):
            client.flows.get("enactr://ops/deploy")
        assert auth_calls == 2  # No retry loop on 401/403

        # Next call must NOT reuse stale jwt-initial; it must call /auth/token again
        phase = "recover"
        client.flows.get("enactr://ops/deploy")
        assert auth_calls == 3
    http_s.close()

    # Async
    a_auth_calls = 0
    a_phase = "initial"

    async def async_handler(request: httpx.Request) -> httpx.Response:
        nonlocal a_auth_calls
        if request.url.path == "/auth/token":
            a_auth_calls += 1
            if a_phase == "initial":
                return _auth_ok("ajwt-initial", expires_in=900)
            if a_phase == "revoke":
                return httpx.Response(status, json={"error": "revoked"})
            return _auth_ok("ajwt-recovered", expires_in=900)
        if request.headers["authorization"] == "Bearer ajwt-initial" and a_phase != "initial":
            return _connect_err(401, "unauthenticated", "stale jwt")
        return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow()))

    async def noop_sleep(_: float) -> None:
        return None

    async with httpx.AsyncClient(transport=httpx.MockTransport(async_handler)) as http_a:
        async with AsyncEnactrClient(
            server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_a, _sleep=noop_sleep
        ) as client:
            await client.flows.get("enactr://ops/deploy")
            assert a_auth_calls == 1

            a_phase = "revoke"
            with pytest.raises(exc_cls):
                await client.flows.get("enactr://ops/deploy")
            assert a_auth_calls == 2

            a_phase = "recover"
            await client.flows.get("enactr://ops/deploy")
            assert a_auth_calls == 3


# ---------------------------------------------------------------------------
# 2. Wire Headers, ActionContext, and Real Loopback ThreadingHTTPServer
# ---------------------------------------------------------------------------


async def test_wire_headers_and_action_context_zero_auth_exchange() -> None:
    seen_headers: list[dict[str, str]] = []
    auth_calls = 0

    def handler(request: httpx.Request) -> httpx.Response:
        nonlocal auth_calls
        if request.url.path == "/auth/token":
            auth_calls += 1
            return _auth_ok("jwt-hdr-1", expires_in=900)
        seen_headers.append(dict(request.headers))
        if request.url.path == "/enactr.v1.FlowService/GetFlow":
            return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow()))
        if request.url.path == "/enactr.runtime.v1.ActionContextService/SetMetadata":
            return _proto_resp(
                action_context_pb2.SetMetadataResponse(
                    metadata=metadata_pb2.Metadata(key="k", value="v", scope="branch:main")
                )
            )
        raise AssertionError(f"Unexpected path {request.url.path}")

    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_s) as root:
        root.flows.get("enactr://ops/deploy")
        root.with_workspace("acme-prod").flows.get("enactr://ops/deploy")

    assert len(seen_headers) == 2
    for hdrs in seen_headers:
        assert hdrs["content-type"] == "application/proto"
        assert hdrs["connect-protocol-version"] == "1"
        assert hdrs["authorization"] == "Bearer jwt-hdr-1"
        assert hdrs["user-agent"] == USER_AGENT
    assert "enactr-workspace" not in seen_headers[0]
    assert seen_headers[1]["enactr-workspace"] == "acme-prod"
    assert auth_calls == 1

    # Sync & Async ActionContext: 0 /auth/token calls, direct ENACTR_ACTION_TOKEN, no enactr-workspace
    action_env = {
        "ENACTR_URL": SERVER_URL,
        "ENACTR_ACTION_TOKEN": RAW_ACTION_TOKEN,
        "ENACTR_WORKSPACE": "acme-prod",
        "ENACTR_RUN_ID": "run-1",
        "ENACTR_ACTION_ID": "act-1",
    }
    seen_headers.clear()
    with ActionContext.from_env(env=action_env, http_client=http_s) as ctx:
        ctx.set_flow_metadata("release.digest", "sha256:abc")
    http_s.close()

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as http_a:
        async with AsyncActionContext.from_env(env=action_env, http_client=http_a) as actx:
            await actx.set_flow_metadata("release.digest", "sha256:abc")

    assert auth_calls == 1  # Zero /auth/token calls from ActionContext / AsyncActionContext
    assert len(seen_headers) == 2
    for hdrs in seen_headers:
        assert hdrs["authorization"] == f"Bearer {RAW_ACTION_TOKEN}"
        assert hdrs["content-type"] == "application/proto"
        assert hdrs["connect-protocol-version"] == "1"
        assert hdrs["user-agent"] == USER_AGENT
        assert "enactr-workspace" not in hdrs


async def test_real_loopback_http_server_tcp_headers_protobuf_and_timeout() -> None:
    """Real TCP socket round-trip via ThreadingHTTPServer on 127.0.0.1:0 (sync + async)."""
    captured_headers: list[dict[str, str]] = []
    slow_get_run = threading.Event()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: Any) -> None:
            return

        def do_POST(self) -> None:  # noqa: N802
            length = int(self.headers.get("Content-Length", "0"))
            body = self.rfile.read(length)
            if self.path == "/auth/token":
                payload = json.loads(body.decode("utf-8"))
                assert payload["token"] == RAW_API_TOKEN
                resp = json.dumps({"access_token": "tcp-jwt-1", "expires_in": 900}).encode("utf-8")
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(resp)))
                self.end_headers()
                self.wfile.write(resp)
                return

            captured_headers.append({k.lower(): v for k, v in self.headers.items()})

            if self.path == "/enactr.v1.FlowService/GetFlow":
                req = flow_pb2.GetFlowRequest()
                req.ParseFromString(body)
                out = flow_pb2.GetFlowResponse(flow=_mk_flow(flow_ref=req.flow_ref)).SerializeToString()
                self.send_response(200)
                self.send_header("Content-Type", "application/proto")
                self.send_header("Content-Length", str(len(out)))
                self.end_headers()
                self.wfile.write(out)
                return

            if self.path == "/enactr.v1.RunService/GetRun":
                # Deliberately stall until released to verify runs.wait() bounds real socket timeout
                slow_get_run.wait(timeout=5.0)
                out = _mk_snapshot("running", is_terminal=False).SerializeToString()
                self.send_response(200)
                self.send_header("Content-Type", "application/proto")
                self.send_header("Content-Length", str(len(out)))
                self.end_headers()
                try:
                    self.wfile.write(out)
                except BrokenPipeError:
                    pass
                return

            self.send_response(404)
            self.end_headers()

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    base_url = f"http://127.0.0.1:{port}"

    try:
        # Sync real TCP round-trip + real timeout bound on runs.wait()
        with EnactrClient(
            server_url=base_url, api_token=RAW_API_TOKEN, workspace="ws-tcp", timeout=30.0
        ) as sc:
            flow = sc.flows.get("enactr://ops/tcp-sync")
            assert flow.flow_ref == "enactr://ops/tcp-sync"

            started = time.monotonic()
            with pytest.raises(UnavailableError) as exc_info:
                sc.runs.wait("enactr://ops/tcp-sync", 1, timeout=0.25, poll_interval=0.05)
            elapsed = time.monotonic() - started
            assert exc_info.value.code == "deadline_exceeded"
            assert elapsed < 2.0, f"runs.wait() hung for {elapsed:.2f}s despite timeout=0.25s"

        # Async real TCP round-trip
        async with AsyncEnactrClient(
            server_url=base_url, api_token=RAW_API_TOKEN, workspace="ws-tcp", timeout=30.0
        ) as ac:
            aflow = await ac.flows.get("enactr://ops/tcp-async")
            assert aflow.flow_ref == "enactr://ops/tcp-async"

        # Verify wire headers observed on real TCP socket
        flow_hdrs = [h for h in captured_headers if h.get("enactr-workspace") == "ws-tcp"]
        assert len(flow_hdrs) >= 2
        for h in flow_hdrs:
            assert h["content-type"] == "application/proto"
            assert h["connect-protocol-version"] == "1"
            assert h["authorization"] == "Bearer tcp-jwt-1"
            assert h["user-agent"] == USER_AGENT
    finally:
        slow_get_run.set()
        server.shutdown()
        server.server_close()
        thread.join(timeout=2.0)


# ---------------------------------------------------------------------------
# 3. Idempotent-Only Retries & Retry-After (Sync + Async)
# ---------------------------------------------------------------------------


async def test_idempotent_retries_and_retry_after_sync_and_async(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    # A. Read-only RPC retries 503, 429 (with Retry-After > 2s NOT truncated to 2s!), and network errors
    sleeps: list[float] = []
    attempts = {"flow": 0, "net": 0, "cap": 0, "auth": 0}
    now = [100.0]

    def sync_sleep(delay: float) -> None:
        sleeps.append(delay)
        now[0] += delay

    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            attempts["auth"] += 1
            if attempts["auth"] == 1:
                return httpx.Response(503, headers={"Retry-After": "3"})
            return _auth_ok("jwt-retry-1")

        if request.url.path == "/enactr.v1.FlowService/GetFlow":
            req = flow_pb2.GetFlowRequest()
            req.ParseFromString(request.content)
            if req.flow_ref == "enactr://ops/retry-after":
                attempts["flow"] += 1
                if attempts["flow"] == 1:
                    return _connect_err(429, "unavailable", "rate limited", headers={"Retry-After": "5"})
                if attempts["flow"] == 2:
                    return _connect_err(503, "unavailable", "upstream down")
                return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow(flow_ref=req.flow_ref)))
            if req.flow_ref == "enactr://ops/net-err":
                attempts["net"] += 1
                if attempts["net"] == 1:
                    raise httpx.ConnectError("connection reset")
                return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow(flow_ref=req.flow_ref)))
            if req.flow_ref == "enactr://ops/retry-bounded":
                attempts["cap"] += 1
                return _connect_err(429, "unavailable", "long wait", headers={"Retry-After": "120"})
        raise AssertionError(f"Unexpected {request.url.path}")

    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(
        server_url=SERVER_URL,
        api_token=RAW_API_TOKEN,
        http_client=http_s,
        timeout=30.0,
        _clock=lambda: now[0],
        _sleep=sync_sleep,
    ) as client:
        # 1. /auth/token 503 with Retry-After: 3 + GetFlow 429 with Retry-After: 5 + 503 backoff
        res = client.flows.get("enactr://ops/retry-after")
        assert res.flow_ref == "enactr://ops/retry-after"
        assert attempts["auth"] == 2
        assert attempts["flow"] == 3
        assert sleeps[0] == 3.0  # /auth/token Retry-After NOT truncated to 2.0
        assert sleeps[1] == 5.0  # RPC Retry-After NOT truncated to 2.0
        assert 0.0 <= sleeps[2] <= 2.0

        # 2. Network error retry succeeds
        sleeps.clear()
        res_net = client.flows.get("enactr://ops/net-err")
        assert res_net.flow_ref == "enactr://ops/net-err"
        assert attempts["net"] == 2
        assert len(sleeps) == 1 and 0.0 <= sleeps[0] <= 2.0

        # 3. Retry-After: 120 bounded by remaining timeout=4.0
        sleeps.clear()
        with pytest.raises(UnavailableError):
            client.raw.flow.get_flow(
                flow_pb2.GetFlowRequest(flow_ref="enactr://ops/retry-bounded"),
                timeout=4.0,
            )
        assert sleeps == [4.0]

        # 4. Network-error retry sleep bounded by remaining timeout=0.05 (even when jitter hits upper=0.25)
        monkeypatch.setattr("enactr._auth_helpers.random.uniform", lambda _a, b: b)
        sleeps.clear()
        attempts["net"] = 0
        with pytest.raises(UnavailableError) as net_timeout_exc:
            client.raw.flow.get_flow(
                flow_pb2.GetFlowRequest(flow_ref="enactr://ops/net-err"),
                timeout=0.05,
            )
        assert net_timeout_exc.value.code == "deadline_exceeded"
        assert sleeps == [pytest.approx(0.05)]
    http_s.close()

    # B. Async read-only retry + Retry-After > 2s
    a_sleeps: list[float] = []
    a_attempts = 0
    a_now = [100.0]

    async def async_sleep(delay: float) -> None:
        a_sleeps.append(delay)
        a_now[0] += delay

    async def async_handler(request: httpx.Request) -> httpx.Response:
        nonlocal a_attempts
        if request.url.path == "/auth/token":
            return _auth_ok("ajwt-retry")
        a_attempts += 1
        if a_attempts == 1:
            return _connect_err(429, "unavailable", "slow down", headers={"Retry-After": "4.5"})
        if a_attempts == 2:
            future_http_date = format_datetime(
                datetime.now(timezone.utc) + timedelta(seconds=6), usegmt=True
            )
            return _connect_err(429, "unavailable", "http date", headers={"Retry-After": future_http_date})
        return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow()))

    async with httpx.AsyncClient(transport=httpx.MockTransport(async_handler)) as http_a:
        async with AsyncEnactrClient(
            server_url=SERVER_URL,
            api_token=RAW_API_TOKEN,
            http_client=http_a,
            timeout=30.0,
            _clock=lambda: a_now[0],
            _sleep=async_sleep,
        ) as client:
            flow = await client.flows.get("enactr://ops/deploy")
            assert flow.id == "flow-1"
            assert a_attempts == 3
            assert a_sleeps[0] == 4.5
            assert 2.5 <= a_sleeps[1] <= 7.0


async def test_mutations_never_auto_retry_on_503_sync_and_async() -> None:
    counts: dict[str, int] = {}

    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            return _auth_ok("jwt-mut")
        counts[request.url.path] = counts.get(request.url.path, 0) + 1
        return _connect_err(503, "unavailable", "transient backend failure")

    # Sync mutations
    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(
        server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_s, _sleep=lambda _: None
    ) as client:
        with pytest.raises(UnavailableError):
            client.runs.create("enactr://ops/deploy")
        with pytest.raises(UnavailableError):
            client.secrets.put("API_KEY", "secret-val")
        with pytest.raises(UnavailableError):
            client.runs.unblock("act-1", fields={"ok": "true"})

    action_env = {
        "ENACTR_URL": SERVER_URL,
        "ENACTR_ACTION_TOKEN": RAW_ACTION_TOKEN,
        "ENACTR_RUN_ID": "run-1",
        "ENACTR_ACTION_ID": "act-1",
    }
    with ActionContext.from_env(env=action_env, http_client=http_s) as ctx:
        with pytest.raises(UnavailableError):
            ctx.upload_actions([CommandAction(key="s1", command="echo hi")])
    http_s.close()

    expected_paths = [
        "/enactr.v1.RunService/CreateRun",
        "/enactr.v1.SecretService/PutSecret",
        "/enactr.v1.RunService/UnblockAction",
        "/enactr.runtime.v1.ActionContextService/UploadActions",
    ]
    for p in expected_paths:
        assert counts[p] == 1, f"Mutation {p} retried! calls={counts[p]}"

    # Async mutations
    counts.clear()

    async def noop_sleep(_: float) -> None:
        return None

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as http_a:
        async with AsyncEnactrClient(
            server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_a, _sleep=noop_sleep
        ) as client:
            with pytest.raises(UnavailableError):
                await client.runs.create("enactr://ops/deploy")
            with pytest.raises(UnavailableError):
                await client.secrets.put("API_KEY", "secret-val")
            with pytest.raises(UnavailableError):
                await client.runs.unblock("act-1")
        async with AsyncActionContext.from_env(env=action_env, http_client=http_a) as actx:
            with pytest.raises(UnavailableError):
                await actx.upload_actions([CommandAction(key="s1", command="echo hi")])

    for p in expected_paths:
        assert counts[p] == 1, f"Async mutation {p} retried! calls={counts[p]}"


# ---------------------------------------------------------------------------
# 4. Error Mapping, Malformed Protobuf & Redaction
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    ("http_status", "connect_code", "expected_cls"),
    [
        (401, "unauthenticated", UnauthenticatedError),
        (403, "permission_denied", PermissionDeniedError),
        (404, "not_found", NotFoundError),
        (412, "failed_precondition", FailedPreconditionError),
        (400, "invalid_argument", InvalidArgumentError),
        (429, "resource_exhausted", ResourceExhaustedError),
        (503, "unavailable", UnavailableError),
        (408, "deadline_exceeded", UnavailableError),
        (500, "internal", EnactrError),
    ],
)
async def test_wire_error_mapping_all_connect_codes_sync_and_async(
    http_status: int, connect_code: str, expected_cls: type[EnactrError]
) -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            return _auth_ok("jwt-err-map")
        return _connect_err(http_status, connect_code, f"err-{connect_code}")

    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(
        server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_s, _sleep=lambda _: None
    ) as sc:
        with pytest.raises(expected_cls) as s_exc:
            sc.runs.create("enactr://ops/deploy")
        assert type(s_exc.value) is expected_cls
        assert s_exc.value.code == connect_code
        assert RAW_API_TOKEN not in str(s_exc.value)
        assert "jwt-err-map" not in str(s_exc.value)
    http_s.close()

    async def noop_sleep(_: float) -> None:
        return None

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as http_a:
        async with AsyncEnactrClient(
            server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_a, _sleep=noop_sleep
        ) as ac:
            with pytest.raises(expected_cls) as a_exc:
                await ac.runs.create("enactr://ops/deploy")
            assert type(a_exc.value) is expected_cls
            assert a_exc.value.code == connect_code


async def test_malformed_http_200_protobuf_raises_unavailable_and_redacts_secrets() -> None:
    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            return _auth_ok("jwt-super-secret-value")
        # Truncated invalid varint / wire tag -> google.protobuf.message.DecodeError
        return httpx.Response(200, content=b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\x01")

    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(
        server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_s, _sleep=lambda _: None
    ) as sc:
        with pytest.raises(UnavailableError) as exc_info:
            sc.secrets.put("DB_PASS", RAW_SECRET_VALUE)
        for text in (str(exc_info.value), repr(exc_info.value), repr(sc), repr(sc._auth)):
            assert RAW_API_TOKEN not in text
            assert "jwt-super-secret-value" not in text
            assert RAW_SECRET_VALUE not in text
    http_s.close()

    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as http_a:
        async with AsyncEnactrClient(
            server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_a
        ) as ac:
            with pytest.raises(UnavailableError) as a_exc:
                await ac.secrets.put("DB_PASS", RAW_SECRET_VALUE)
            assert RAW_SECRET_VALUE not in str(a_exc.value)
            assert "jwt-super-secret-value" not in str(a_exc.value)


# ---------------------------------------------------------------------------
# 5. Lazy Pagination (flows.iter, runs.iter, secrets.iter_events + edge guards)
# ---------------------------------------------------------------------------


async def test_lazy_pagination_and_early_break_sync_and_async() -> None:
    flow_tokens_seen: list[str] = []
    run_tokens_seen: list[str] = []
    secret_before_ids_seen: list[int] = []

    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            return _auth_ok("jwt-page")

        if request.url.path == "/enactr.v1.FlowService/ListFlows":
            req = flow_pb2.ListFlowsRequest()
            req.ParseFromString(request.content)
            flow_tokens_seen.append(req.page_token)
            if req.page_token == "":
                return _proto_resp(
                    flow_pb2.ListFlowsResponse(
                        flows=[_mk_flow("f1"), _mk_flow("f2")], next_page_token="p2", total_count=4
                    )
                )
            if req.page_token == "p2":
                # Empty intermediate page with non-empty next_page_token must NOT stop early
                return _proto_resp(
                    flow_pb2.ListFlowsResponse(flows=[], next_page_token="p3", total_count=4)
                )
            return _proto_resp(
                flow_pb2.ListFlowsResponse(
                    flows=[_mk_flow("f3"), _mk_flow("f4")], next_page_token="", total_count=4
                )
            )

        if request.url.path == "/enactr.v1.RunService/ListRuns":
            req = run_pb2.ListRunsRequest()
            req.ParseFromString(request.content)
            run_tokens_seen.append(req.page_token)
            if req.page_token == "":
                return _proto_resp(
                    run_pb2.ListRunsResponse(
                        runs=[_mk_run("r1", 1), _mk_run("r2", 2)], next_page_token="r-p2"
                    )
                )
            return _proto_resp(
                run_pb2.ListRunsResponse(runs=[_mk_run("r3", 3)], next_page_token="")
            )

        if request.url.path == "/enactr.v1.SecretService/ListSecretEvents":
            req = secret_pb2.ListSecretEventsRequest()
            req.ParseFromString(request.content)
            secret_before_ids_seen.append(req.before_id)
            if req.before_id == 0:
                return _proto_resp(
                    secret_pb2.ListSecretEventsResponse(
                        events=[
                            secret_pb2.WorkspaceSecretEvent(id=100, event_type="accessed"),
                            secret_pb2.WorkspaceSecretEvent(id=90, event_type="accessed"),
                        ]
                    )
                )
            if req.before_id == 90:
                return _proto_resp(
                    secret_pb2.ListSecretEventsResponse(
                        events=[
                            secret_pb2.WorkspaceSecretEvent(id=80, event_type="updated"),
                            secret_pb2.WorkspaceSecretEvent(id=70, event_type="created"),
                        ]
                    )
                )
            return _proto_resp(
                secret_pb2.ListSecretEventsResponse(
                    events=[secret_pb2.WorkspaceSecretEvent(id=60, event_type="created")]
                )
            )

        raise AssertionError(f"Unexpected path {request.url.path}")

    # Sync
    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_s) as sc:
        # Full flow walk across empty intermediate page
        all_flows = [f.id for f in sc.flows.iter(page_size=2)]
        assert all_flows == ["f1", "f2", "f3", "f4"]
        assert flow_tokens_seen == ["", "p2", "p3"]

        # Early break stops before fetching page 2
        flow_tokens_seen.clear()
        for f in sc.flows.iter(page_size=2):
            assert f.id == "f1"
            break
        assert flow_tokens_seen == [""]

        # Runs lazy iter + early break
        for r in sc.runs.iter(flow_ref="enactr://ops/deploy", page_size=2):
            assert r.id == "r1"
            break
        assert run_tokens_seen == [""]

        # Secret events full descending walk + early break
        all_ev_ids = [ev.id for ev in sc.secrets.iter_events(page_size=2)]
        assert all_ev_ids == [100, 90, 80, 70, 60]
        assert secret_before_ids_seen == [0, 90, 70]

        secret_before_ids_seen.clear()
        taken: list[int] = []
        for ev in sc.secrets.iter_events(page_size=2):
            taken.append(ev.id)
            if len(taken) == 2:
                break
        assert taken == [100, 90]
        assert secret_before_ids_seen == [0]
    http_s.close()

    # Async
    flow_tokens_seen.clear()
    run_tokens_seen.clear()
    secret_before_ids_seen.clear()
    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as http_a:
        async with AsyncEnactrClient(server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_a) as ac:
            aflows = [f.id async for f in ac.flows.iter(page_size=2)]
            assert aflows == ["f1", "f2", "f3", "f4"]
            assert flow_tokens_seen == ["", "p2", "p3"]

            aruns: list[str] = []
            async for r in ac.runs.iter(page_size=2):
                aruns.append(r.id)
                break
            assert aruns == ["r1"]
            assert run_tokens_seen == [""]

            a_ev_ids: list[int] = []
            async for ev in ac.secrets.iter_events(page_size=2):
                a_ev_ids.append(ev.id)
                if len(a_ev_ids) == 3:
                    break
            assert a_ev_ids == [100, 90, 80]
            assert secret_before_ids_seen == [0, 90]

    # Guard against cycle (next_token == token) and non-decreasing / <=0 before_id
    cycle_calls = 0

    def cyclic_page(tok: str) -> tuple[list[int], str]:
        nonlocal cycle_calls
        cycle_calls += 1
        return ([1], tok or "stuck")

    assert list(iter_page_token(cyclic_page)) == [1, 1]
    assert cycle_calls == 2

    async def async_cyclic_page(tok: str) -> tuple[list[int], str]:
        return ([1], tok or "stuck")

    assert [x async for x in aiter_page_token(async_cyclic_page)] == [1, 1]

    non_dec_calls = 0

    def non_decreasing_events(before_id: int) -> list[int]:
        nonlocal non_dec_calls
        non_dec_calls += 1
        return [10, 10] if before_id == 0 else [10, 12]

    assert list(iter_before_id(non_decreasing_events, get_id=lambda x: x, limit=2)) == [10, 10, 10, 12]
    assert non_dec_calls == 2

    async def async_zero_events(_: int) -> list[int]:
        return [5, 0]

    assert [x async for x in aiter_before_id(async_zero_events, get_id=lambda x: x, limit=2)] == [5, 0]


# ---------------------------------------------------------------------------
# 6. Adaptive runs.wait() (Sync + Async, Deduplication, stop_on_blocked, Timeout, Cancellation)
# ---------------------------------------------------------------------------


async def test_runs_wait_transitions_dedup_stop_on_blocked_and_cancellation() -> None:
    # A. Sync transitions: queued -> blocked (act-b1) -> blocked (act-b1 again) -> succeeded
    snaps = [
        _mk_snapshot("queued", is_terminal=False, actions=[_mk_action("act-1", "build", "queued")]),
        _mk_snapshot("running", is_terminal=False, actions=[_mk_action("act-b1", "approve", "blocked")]),
        _mk_snapshot("running", is_terminal=False, actions=[_mk_action("act-b1", "approve", "blocked")]),
        _mk_snapshot("succeeded", is_terminal=True, actions=[_mk_action("act-b1", "approve", "succeeded")]),
    ]
    idx = [0]
    now = [0.0]
    sleeps: list[float] = []
    seen_timeouts: list[float | None] = []

    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            return _auth_ok("jwt-wait")
        timeout_ext = request.extensions.get("timeout", {})
        seen_timeouts.append(timeout_ext.get("read"))
        snap = snaps[min(idx[0], len(snaps) - 1)]
        idx[0] += 1
        return _proto_resp(snap)

    def fake_sleep(d: float) -> None:
        sleeps.append(d)
        now[0] += d

    updates: list[str] = []
    blocked_ids: list[str] = []
    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(
        server_url=SERVER_URL,
        api_token=RAW_API_TOKEN,
        http_client=http_s,
        _clock=lambda: now[0],
        _sleep=fake_sleep,
    ) as sc:
        final = sc.runs.wait(
            "enactr://ops/deploy",
            7,
            timeout=60.0,
            poll_interval=1.0,
            max_poll_interval=5.0,
            on_update=lambda s: updates.append(s.run.state),
            on_blocked_action=lambda a: blocked_ids.append(a.id),
        )
        assert final.run.state == "succeeded"
        # Snapshot 2 & 3 had identical fingerprint -> on_update fired 3 times, not 4
        assert updates == ["queued", "running", "succeeded"]
        # act-b1 notified exactly ONCE despite appearing blocked in 2 polls
        assert blocked_ids == ["act-b1"]
        # Remaining timeout passed into each GetRun call shrinks monotonically
        assert len(seen_timeouts) == 4
        assert seen_timeouts[0] == 60.0
        assert all(t is not None and 0 < t <= 60.0 for t in seen_timeouts)
        assert seen_timeouts[-1] < seen_timeouts[0]

        # stop_on_blocked=True returns on action-level block
        snaps[:] = [_mk_snapshot("running", is_terminal=False, actions=[_mk_action("act-b2", "gate", "blocked")])]
        idx[0] = 0
        res_act_blk = sc.runs.wait("enactr://ops/deploy", 7, stop_on_blocked=True)
        assert res_act_blk.graph.entries[0].action is not None
        assert res_act_blk.graph.entries[0].action.state == "blocked"

        # stop_on_blocked=True returns on run-level untrusted PR block (no blocked actions)
        snaps[:] = [_mk_snapshot("blocked", is_terminal=False, actions=[])]
        idx[0] = 0
        res_run_blk = sc.runs.wait("enactr://ops/deploy", 7, stop_on_blocked=True)
        assert res_run_blk.run.state == "blocked"

        # Invalid wait parameters rejected
        with pytest.raises(InvalidArgumentError):
            sc.runs.wait("enactr://ops/deploy", 7, poll_interval=0)
        with pytest.raises(InvalidArgumentError):
            sc.runs.wait("enactr://ops/deploy", 7, max_poll_interval=-1)
        with pytest.raises(InvalidArgumentError):
            sc.runs.wait("enactr://ops/deploy", 7, timeout=-0.5)
    http_s.close()

    # Jitter never exceeds max_poll_interval across many samples
    for elapsed in (0.0, 50.0, 200.0):
        for _ in range(50):
            assert next_poll_delay(elapsed, 1.0, 2.5) <= 2.5

    # B. Async wait(): async callbacks + remaining timeout bound + asyncio.CancelledError prompt cancellation
    a_updates: list[str] = []
    a_blocked: list[str] = []
    a_timeouts: list[float | None] = []
    a_now = [0.0]
    a_snaps = [
        _mk_snapshot("queued", is_terminal=False),
        _mk_snapshot("running", is_terminal=False, actions=[_mk_action("act-ab1", "gate", "blocked")]),
        _mk_snapshot("succeeded", is_terminal=True),
    ]
    a_idx = [0]

    async def a_handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            return _auth_ok("ajwt-wait")
        a_timeouts.append(request.extensions.get("timeout", {}).get("read"))
        snap = a_snaps[min(a_idx[0], len(a_snaps) - 1)]
        a_idx[0] += 1
        return _proto_resp(snap)

    async def on_upd(s: Any) -> None:
        a_updates.append(s.run.state)

    async def on_blk(a: Any) -> None:
        a_blocked.append(a.id)

    async def fast_sleep(d: float) -> None:
        a_now[0] += d
        await asyncio.sleep(0)

    async with httpx.AsyncClient(transport=httpx.MockTransport(a_handler)) as http_a:
        async with AsyncEnactrClient(
            server_url=SERVER_URL,
            api_token=RAW_API_TOKEN,
            http_client=http_a,
            _clock=lambda: a_now[0],
            _sleep=fast_sleep,
        ) as ac:
            afinal = await ac.runs.wait(
                "enactr://ops/deploy", 8, timeout=30.0, on_update=on_upd, on_blocked_action=on_blk
            )
            assert afinal.run.state == "succeeded"
            assert a_updates == ["queued", "running", "succeeded"]
            assert a_blocked == ["act-ab1"]
            assert a_timeouts[0] == 30.0
            assert a_timeouts[-1] is not None and a_timeouts[-1] < 30.0

    # Cancellation during asyncio.sleep
    async def never_done_handler(request: httpx.Request) -> httpx.Response:
        if request.url.path == "/auth/token":
            return _auth_ok("ajwt-cancel")
        return _proto_resp(_mk_snapshot("running", is_terminal=False))

    sleep_started = asyncio.Event()

    async def cancellable_sleep(d: float) -> None:
        sleep_started.set()
        await asyncio.sleep(d)

    async with httpx.AsyncClient(transport=httpx.MockTransport(never_done_handler)) as http_c:
        async with AsyncEnactrClient(
            server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_c, _sleep=cancellable_sleep
        ) as ac:
            task = asyncio.create_task(ac.runs.wait("enactr://ops/deploy", 9, poll_interval=10.0))
            await asyncio.wait_for(sleep_started.wait(), timeout=2.0)
            task.cancel()
            with pytest.raises(asyncio.CancelledError):
                await task


# ---------------------------------------------------------------------------
# 7. Full Service Round-Trips (Tri-State Scope!) & Zero-Network enactr.flow
# ---------------------------------------------------------------------------


async def test_all_services_and_action_context_wire_roundtrips_and_tristate_scope() -> None:
    # Verify history_limit was removed from Layer 2 flows.list()
    assert "history_limit" not in inspect.signature(EnactrClient.from_env).parameters
    from enactr.resources.flows import AsyncFlowsResource, FlowsResource

    assert "history_limit" not in inspect.signature(FlowsResource.list).parameters
    assert "history_limit" not in inspect.signature(AsyncFlowsResource.list).parameters

    observed_meta_scopes: list[tuple[str, bool, str]] = []

    def handler(request: httpx.Request) -> httpx.Response:
        p = request.url.path
        if p == "/auth/token":
            return _auth_ok("jwt-rt")

        # FlowService
        if p == "/enactr.v1.FlowService/GetFlow":
            req = flow_pb2.GetFlowRequest()
            req.ParseFromString(request.content)
            return _proto_resp(flow_pb2.GetFlowResponse(flow=_mk_flow(flow_ref=req.flow_ref)))
        if p == "/enactr.v1.FlowService/ListFlows":
            req = flow_pb2.ListFlowsRequest()
            req.ParseFromString(request.content)
            return _proto_resp(flow_pb2.ListFlowsResponse(flows=[_mk_flow()], total_count=1))
        if p == "/enactr.v1.FlowService/PutFlow":
            req = flow_pb2.PutFlowRequest()
            req.ParseFromString(request.content)
            assert "echo hello" in req.content
            return _proto_resp(flow_pb2.PutFlowResponse(flow=_mk_flow(flow_ref=req.flow_ref), sha="sha-put"))
        if p == "/enactr.v1.FlowService/GetFlowSource":
            return _proto_resp(flow_pb2.GetFlowSourceResponse(content="actions:\n- command: hi\n", sha="sha-src"))
        if p == "/enactr.v1.FlowService/DeleteFlow":
            return _proto_resp(flow_pb2.DeleteFlowResponse())
        if p == "/enactr.v1.FlowService/DisableFlow":
            return _proto_resp(flow_pb2.DisableFlowResponse(flow=_mk_flow()))
        if p == "/enactr.v1.FlowService/EnableFlow":
            return _proto_resp(flow_pb2.EnableFlowResponse(flow=_mk_flow()))

        # RunService
        if p == "/enactr.v1.RunService/CreateRun":
            return _proto_resp(run_pb2.CreateRunResponse(run=_mk_run(number=5)))
        if p == "/enactr.v1.RunService/GetDispatchInputs":
            return _proto_resp(
                run_pb2.GetDispatchInputsResponse(
                    ref="refs/heads/main",
                    ref_type="branch",
                    sha="abc",
                    inputs=[run_pb2.DispatchInput(name="env", type="string", required=True)],
                )
            )
        if p == "/enactr.v1.RunService/GetRun":
            return _proto_resp(_mk_snapshot("succeeded", is_terminal=True))
        if p == "/enactr.v1.RunService/ListRuns":
            return _proto_resp(run_pb2.ListRunsResponse(runs=[_mk_run(number=5)]))
        if p == "/enactr.v1.RunService/CancelRun":
            return _proto_resp(run_pb2.CancelRunResponse(run=_mk_run(state="canceled")))
        if p == "/enactr.v1.RunService/RetryRun":
            return _proto_resp(run_pb2.RetryRunResponse(run=_mk_run(state="queued", is_terminal=False)))
        if p == "/enactr.v1.RunService/ApproveRun":
            return _proto_resp(run_pb2.ApproveRunResponse(run=_mk_run(state="running", is_terminal=False)))
        if p == "/enactr.v1.RunService/UnblockAction":
            return _proto_resp(run_pb2.UnblockActionResponse(action=_mk_action("act-1", "gate", "succeeded")))
        if p == "/enactr.v1.RunService/SetMetaData":
            return _proto_resp(run_pb2.SetMetaDataResponse())
        if p == "/enactr.v1.RunService/GetMetaData":
            return _proto_resp(run_pb2.GetMetaDataResponse(value="run-meta-val"))
        if p == "/enactr.v1.RunService/CreateAnnotation":
            req = run_pb2.CreateAnnotationRequest()
            req.ParseFromString(request.content)
            return _proto_resp(
                run_pb2.CreateAnnotationResponse(
                    annotation=run_pb2.Annotation(
                        id="ann-1", run_id=req.run_id, action_id=req.action_id, style=req.style, body=req.body
                    )
                )
            )

        # MetadataService — record proto3 optional scope presence!
        if p == "/enactr.v1.MetadataService/GetMetadata":
            req = metadata_pb2.GetMetadataRequest()
            req.ParseFromString(request.content)
            observed_meta_scopes.append(("get", req.HasField("scope"), req.scope))
            return _proto_resp(
                metadata_pb2.GetMetadataResponse(
                    metadata=metadata_pb2.Metadata(flow_id="f1", scope=req.scope, key=req.key, value="val")
                )
            )
        if p == "/enactr.v1.MetadataService/ListMetadata":
            req = metadata_pb2.ListMetadataRequest()
            req.ParseFromString(request.content)
            observed_meta_scopes.append(("list", req.HasField("scope"), req.scope))
            return _proto_resp(
                metadata_pb2.ListMetadataResponse(
                    metadata=[metadata_pb2.Metadata(flow_id="f1", scope=req.scope, key="k1", value="v1")]
                )
            )
        if p == "/enactr.v1.MetadataService/DeleteMetadata":
            req = metadata_pb2.DeleteMetadataRequest()
            req.ParseFromString(request.content)
            observed_meta_scopes.append(("delete", req.HasField("scope"), req.scope))
            return _proto_resp(metadata_pb2.DeleteMetadataResponse())

        # SecretService
        if p == "/enactr.v1.SecretService/PutSecret":
            return _proto_resp(
                secret_pb2.PutSecretResponse(secret=secret_pb2.WorkspaceSecret(id="s1", name="API_KEY"))
            )
        if p == "/enactr.v1.SecretService/ListSecrets":
            return _proto_resp(
                secret_pb2.ListSecretsResponse(secrets=[secret_pb2.WorkspaceSecret(id="s1", name="API_KEY")])
            )
        if p == "/enactr.v1.SecretService/DeleteSecret":
            return _proto_resp(secret_pb2.DeleteSecretResponse())

        # VariableService
        if p == "/enactr.v1.VariableService/PutVariable":
            return _proto_resp(
                variable_pb2.PutVariableResponse(
                    variable=variable_pb2.WorkspaceVariable(id="v1", name="REGION", value="us-east-1")
                )
            )
        if p == "/enactr.v1.VariableService/GetVariable":
            return _proto_resp(
                variable_pb2.GetVariableResponse(
                    variable=variable_pb2.WorkspaceVariable(id="v1", name="REGION", value="us-east-1")
                )
            )
        if p == "/enactr.v1.VariableService/ListVariables":
            return _proto_resp(
                variable_pb2.ListVariablesResponse(
                    variables=[variable_pb2.WorkspaceVariable(id="v1", name="REGION", value="us-east-1")]
                )
            )
        if p == "/enactr.v1.VariableService/DeleteVariable":
            return _proto_resp(variable_pb2.DeleteVariableResponse())

        # ActionContextService
        if p == "/enactr.runtime.v1.ActionContextService/UploadActions":
            req = action_context_pb2.UploadActionsRequest()
            req.ParseFromString(request.content)
            assert req.run_id == "run-1" and req.action_id == "act-1"
            return _proto_resp(
                action_context_pb2.UploadActionsResponse(
                    actions_created=1, inserted_actions=[_mk_action("act-new", "s1", "queued")]
                )
            )
        if p == "/enactr.runtime.v1.ActionContextService/SetMetadata":
            req = action_context_pb2.SetMetadataRequest()
            req.ParseFromString(request.content)
            return _proto_resp(
                action_context_pb2.SetMetadataResponse(
                    metadata=metadata_pb2.Metadata(flow_id="f1", scope="", key=req.key, value=req.value)
                )
            )

        raise AssertionError(f"Unhandled procedure: {p}")

    sample_flow = Flow(name="Demo").add(CommandAction(key="hi", command="echo hello"))

    # --- Sync round-trips ---
    http_s = httpx.Client(transport=httpx.MockTransport(handler))
    with EnactrClient(server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_s) as sc:
        assert sc.flows.get("enactr://ops/deploy").id == "flow-1"
        assert len(sc.flows.list(health=[FlowHealth.PASSING], sort=FlowSort.NAME).flows) == 1
        assert sc.flows.put("enactr://ops/deploy", sample_flow).sha == "sha-put"
        assert sc.flows.get_source("enactr://ops/deploy").sha == "sha-src"
        sc.flows.delete("enactr://ops/deploy")
        assert sc.flows.disable("enactr://ops/deploy", reason="maint").id == "flow-1"
        assert sc.flows.enable("enactr://ops/deploy").id == "flow-1"

        assert sc.runs.create("enactr://ops/deploy", inputs={"a": "b"}).number == 5
        assert sc.runs.get_dispatch_inputs("enactr://ops/deploy").inputs[0].name == "env"
        assert sc.runs.get("enactr://ops/deploy", 5).run.state == "succeeded"
        assert len(sc.runs.list(flow_ref="enactr://ops/deploy").runs) == 1
        assert sc.runs.cancel("enactr://ops/deploy", 5).state == "canceled"
        assert sc.runs.retry("enactr://ops/deploy", 5, failed_only=True).state == "queued"
        assert sc.runs.approve("enactr://ops/deploy#5").state == "running"
        assert sc.runs.unblock("act-1", fields={"ok": "yes"}).state == "succeeded"
        sc.runs.set_metadata("run-1", "k", "v")
        assert sc.runs.get_metadata("run-1", "k") == "run-meta-val"
        assert sc.runs.annotate("run-1", "info", "note", action_id="act-1").id == "ann-1"

        # Tri-state scope verification: None vs "" vs "staging"
        sc.metadata.get("enactr://ops/deploy", "rel.ver", scope=None)
        sc.metadata.get("enactr://ops/deploy", "rel.ver", scope="")
        sc.metadata.get("enactr://ops/deploy", "rel.ver", scope="staging")
        sc.metadata.list("enactr://ops/deploy", scope=None)
        sc.metadata.list("enactr://ops/deploy", scope="")
        sc.metadata.list("enactr://ops/deploy", scope="staging")
        sc.metadata.delete("enactr://ops/deploy", "rel.ver", scope=None)
        sc.metadata.delete("enactr://ops/deploy", "rel.ver", scope="")
        sc.metadata.delete("enactr://ops/deploy", "rel.ver", scope="staging")

        assert sc.secrets.put("API_KEY", "val").name == "API_KEY"
        assert len(sc.secrets.list()) == 1
        sc.secrets.delete("API_KEY")

        assert sc.variables.put("REGION", "us-east-1").value == "us-east-1"
        assert sc.variables.get("REGION").value == "us-east-1"
        assert len(sc.variables.list()) == 1
        sc.variables.delete("REGION")

        # Layer 0 raw escape hatch
        raw_resp = sc.raw.flow.get_flow(flow_pb2.GetFlowRequest(flow_ref="enactr://ops/raw"))
        assert raw_resp.flow.flow_ref == "enactr://ops/raw"

    assert observed_meta_scopes == [
        ("get", False, ""),
        ("get", True, ""),
        ("get", True, "staging"),
        ("list", False, ""),
        ("list", True, ""),
        ("list", True, "staging"),
        ("delete", False, ""),
        ("delete", True, ""),
        ("delete", True, "staging"),
    ]

    # Sync ActionContext round-trips
    action_env = {
        "ENACTR_URL": SERVER_URL,
        "ENACTR_ACTION_TOKEN": RAW_ACTION_TOKEN,
        "ENACTR_RUN_ID": "run-1",
        "ENACTR_ACTION_ID": "act-1",
    }
    observed_meta_scopes.clear()
    with ActionContext.from_env(env=action_env, http_client=http_s) as ctx:
        up = ctx.upload_actions([CommandAction(key="s1", command="echo hi")])
        assert up.actions_created == 1
        assert ctx.set_flow_metadata("rel.ver", "1.0.0").value == "1.0.0"
        ctx.get_flow_metadata("rel.ver", scope=None)
        ctx.get_flow_metadata("rel.ver", scope="")
        ctx.list_flow_metadata(scope="staging")
        ctx.set_run_metadata("k", "v")
        assert ctx.get_run_metadata("k") == "run-meta-val"
        assert ctx.annotate("success", "done").action_id == "act-1"
        assert ctx.annotate("info", "run note", run_level=True).action_id == ""
    http_s.close()

    assert observed_meta_scopes == [
        ("get", False, ""),
        ("get", True, ""),
        ("list", True, "staging"),
    ]

    # --- Async round-trips ---
    observed_meta_scopes.clear()
    async with httpx.AsyncClient(transport=httpx.MockTransport(handler)) as http_a:
        async with AsyncEnactrClient(server_url=SERVER_URL, api_token=RAW_API_TOKEN, http_client=http_a) as ac:
            assert (await ac.flows.get("enactr://ops/deploy")).id == "flow-1"
            assert len((await ac.flows.list()).flows) == 1
            assert (await ac.flows.put("enactr://ops/deploy", sample_flow)).sha == "sha-put"
            assert (await ac.flows.get_source("enactr://ops/deploy")).sha == "sha-src"
            await ac.flows.delete("enactr://ops/deploy")
            assert (await ac.flows.disable("enactr://ops/deploy")).id == "flow-1"
            assert (await ac.flows.enable("enactr://ops/deploy")).id == "flow-1"

            assert (await ac.runs.create("enactr://ops/deploy")).number == 5
            assert (await ac.runs.get_dispatch_inputs("enactr://ops/deploy")).sha == "abc"
            assert (await ac.runs.get("enactr://ops/deploy", 5)).run.state == "succeeded"
            assert len((await ac.runs.list()).runs) == 1
            assert (await ac.runs.cancel("enactr://ops/deploy", 5)).state == "canceled"
            assert (await ac.runs.retry("enactr://ops/deploy", 5)).state == "queued"
            assert (await ac.runs.approve("enactr://ops/deploy#5")).state == "running"
            assert (await ac.runs.unblock("act-1")).state == "succeeded"
            await ac.runs.set_metadata("run-1", "k", "v")
            assert await ac.runs.get_metadata("run-1", "k") == "run-meta-val"
            assert (await ac.runs.annotate("run-1", "warning", "warn")).id == "ann-1"

            await ac.metadata.get("enactr://ops/deploy", "rel.ver", scope=None)
            await ac.metadata.get("enactr://ops/deploy", "rel.ver", scope="")
            await ac.metadata.get("enactr://ops/deploy", "rel.ver", scope="staging")
            await ac.metadata.list("enactr://ops/deploy", scope=None)
            await ac.metadata.delete("enactr://ops/deploy", "rel.ver", scope="")

            assert (await ac.secrets.put("API_KEY", b"val")).name == "API_KEY"
            assert len(await ac.secrets.list()) == 1
            await ac.secrets.delete("API_KEY")

            assert (await ac.variables.put("REGION", "us-east-1")).value == "us-east-1"
            assert (await ac.variables.get("REGION")).value == "us-east-1"
            assert len(await ac.variables.list()) == 1
            await ac.variables.delete("REGION")

            raw_a = await ac.raw.flow.get_flow(flow_pb2.GetFlowRequest(flow_ref="enactr://ops/araw"))
            assert raw_a.flow.flow_ref == "enactr://ops/araw"

        async with AsyncActionContext.from_env(env=action_env, http_client=http_a) as actx:
            assert (await actx.upload_actions("actions:\n  - command: echo hi\n")).actions_created == 1
            assert (await actx.set_flow_metadata("rel.ver", "2.0.0")).value == "2.0.0"
            await actx.get_flow_metadata("rel.ver", scope="staging")
            await actx.list_flow_metadata(scope="")
            await actx.set_run_metadata("k", "v")
            assert await actx.get_run_metadata("k") == "run-meta-val"
            assert (await actx.annotate("error", "boom", run_level=True)).action_id == ""

    assert observed_meta_scopes == [
        ("get", False, ""),
        ("get", True, ""),
        ("get", True, "staging"),
        ("list", False, ""),
        ("delete", True, ""),
        ("get", True, "staging"),
        ("list", True, ""),
    ]


def test_zero_network_import_enactr_flow_in_clean_subprocess_and_lazy_getattr() -> None:
    """Verify `import enactr.flow` loads ZERO httpx or google.protobuf modules."""
    code = (
        "import sys\n"
        "import enactr\n"
        "import enactr.flow\n"
        "f = enactr.flow.Flow(name='ZeroNet').add(enactr.flow.CommandAction(key='a', command='echo ok'))\n"
        "assert 'ZeroNet' in f.to_yaml()\n"
        "loaded = set(sys.modules)\n"
        "assert 'httpx' not in loaded, f'httpx unexpectedly loaded: {[m for m in loaded if m.startswith(\"httpx\")]}'\n"
        "assert not any(m == 'google' or m.startswith('google.protobuf') for m in loaded), "
        "f'protobuf unexpectedly loaded: {[m for m in loaded if \"protobuf\" in m]}'\n"
        "assert 'enactr.client' not in loaded\n"
        "assert 'enactr.auth' not in loaded\n"
        "assert 'enactr.action' not in loaded\n"
        "assert enactr.__version__ == '0.1.0'\n"
        "try:\n"
        "    getattr(enactr, 'DoesNotExist')\n"
        "    raise AssertionError('Expected AttributeError')\n"
        "except AttributeError:\n"
        "    pass\n"
    )
    proc = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        check=False,
    )
    assert proc.returncode == 0, f"Subprocess failed:\nSTDOUT:\n{proc.stdout}\nSTDERR:\n{proc.stderr}"


def test_constructor_validation_does_not_leak_owned_httpx_client(monkeypatch: pytest.MonkeyPatch) -> None:
    """Validating api_token / action_token / ActionEnv before httpx.Client instantiation prevents leaks."""
    created_sync = 0
    created_async = 0

    orig_client = httpx.Client
    orig_async_client = httpx.AsyncClient

    def spy_client(*args: Any, **kwargs: Any) -> httpx.Client:
        nonlocal created_sync
        created_sync += 1
        return orig_client(*args, **kwargs)

    def spy_async_client(*args: Any, **kwargs: Any) -> httpx.AsyncClient:
        nonlocal created_async
        created_async += 1
        return orig_async_client(*args, **kwargs)

    monkeypatch.setattr(httpx, "Client", spy_client)
    monkeypatch.setattr(httpx, "AsyncClient", spy_async_client)

    with pytest.raises(ConfigError):
        EnactrClient(server_url=SERVER_URL, api_token="   ")
    with pytest.raises(ConfigError):
        AsyncEnactrClient(server_url=SERVER_URL, api_token="")
    with pytest.raises(ConfigError):
        ActionContext(server_url=SERVER_URL, action_token="   ")
    with pytest.raises(ConfigError):
        AsyncActionContext(server_url=SERVER_URL, action_token="")
    with pytest.raises(ConfigError):
        ActionContext(
            server_url=SERVER_URL,
            action_token=RAW_ACTION_TOKEN,
            env={"ENACTR_RUN_NUMBER": "not-an-int"},
        )
    with pytest.raises(ConfigError):
        AsyncActionContext(
            server_url=SERVER_URL,
            action_token=RAW_ACTION_TOKEN,
            env={"ENACTR_RUN_NUMBER": "not-an-int"},
        )

    assert created_sync == 0
    assert created_async == 0
