"""Exhaustive zero-mock contract tests for EnactrClient, AsyncEnactrClient, errors, and protobufs."""

from __future__ import annotations

from datetime import datetime, timedelta, timezone

import httpx
import pytest
from google.protobuf.duration_pb2 import Duration as ProtoDuration
from google.protobuf.timestamp_pb2 import Timestamp as ProtoTimestamp

from enactr import (
    ActionGraphEntryKind,
    ActionGraphFanoutKind,
    AsyncEnactrClient,
    ConfigError,
    EnactrClient,
    EnactrError,
    FailedPreconditionError,
    FlowHealth,
    FlowSort,
    FlowValidationError,
    InvalidArgumentError,
    NotFoundError,
    PermissionDeniedError,
    ResourceExhaustedError,
    UnauthenticatedError,
    UnavailableError,
)
from enactr._convert import (
    action_from_proto,
    annotation_from_proto,
    dispatch_input_from_proto,
    flow_from_proto,
    metadata_from_proto,
    resources_from_proto,
    run_from_proto,
    run_snapshot_from_proto,
    secret_event_from_proto,
    secret_from_proto,
    upload_actions_from_proto,
    variable_from_proto,
)
from enactr._auth_helpers import parse_exchange_response
from enactr.auth import (
    AsyncStaticTokenProvider,
    RedactedToken,
    StaticTokenProvider,
    compute_refresh_at,
    compute_retry_delay,
    normalize_and_validate_server_url,
    parse_retry_after,
)
from enactr.errors import (
    CONNECT_CODE_TO_ERROR,
    HTTP_STATUS_TO_CONNECT_CODE,
    error_from_connect,
    error_from_http_response,
)
from enactr.flow import Flow
from enactr.proto.enactr.runtime.v1 import action_context_pb2
from enactr.proto.enactr.v1 import (
    common_pb2,
    flow_pb2,
    metadata_pb2,
    run_pb2,
    secret_pb2,
    variable_pb2,
)
from enactr.types import (
    MAX_METADATA_VALUE_BYTES,
    MAX_SECRET_OR_VARIABLE_BYTES,
    validate_flow_ref,
    validate_metadata_key,
    validate_metadata_value,
    validate_run_number,
    validate_secret_payload,
    validate_variable_payload,
)

RAW_API_TOKEN = "en_api_contract_secret_token_987654321"
RAW_ACTION_TOKEN = "eyJhbGciOiJFUzI1NiJ9.action_contract_payload.sig123"


# ---------------------------------------------------------------------------
# 1. URL & TLS Validation (Sync + Async)
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    ("raw_url", "expected"),
    [
        ("https://api.enactr.io", "https://api.enactr.io"),
        ("https://api.enactr.io/", "https://api.enactr.io"),
        ("  https://api.enactr.io///  ", "https://api.enactr.io"),
        ("https://api.enactr.io:8443/v1/", "https://api.enactr.io:8443/v1"),
        ("http://127.0.0.1:8080", "http://127.0.0.1:8080"),
        ("http://127.0.0.1:8080/", "http://127.0.0.1:8080"),
        ("http://localhost:8080", "http://localhost:8080"),
        ("http://LOCALHOST:8080/", "http://LOCALHOST:8080"),
        ("http://[::1]:8080", "http://[::1]:8080"),
        ("http://[::1]:8080///", "http://[::1]:8080"),
    ],
)
async def test_client_accepts_https_and_loopback_http_and_normalizes(
    raw_url: str, expected: str
) -> None:
    assert normalize_and_validate_server_url(raw_url) == expected
    with EnactrClient(server_url=raw_url, api_token=RAW_API_TOKEN) as sync_client:
        assert sync_client._server_url == expected
    async with AsyncEnactrClient(server_url=raw_url, api_token=RAW_API_TOKEN) as async_client:
        assert async_client._server_url == expected


@pytest.mark.parametrize(
    "bad_url",
    [
        "http://api.enactr.io",
        "http://api.enactr.io:8080",
        "http://10.0.0.1:8080",
        "http://192.168.1.5:8080",
        "http://[::2]:8080",
    ],
)
async def test_client_rejects_non_loopback_http_unless_explicitly_allowed(bad_url: str) -> None:
    with pytest.raises(ConfigError):
        EnactrClient(server_url=bad_url, api_token=RAW_API_TOKEN)
    with pytest.raises(ConfigError):
        AsyncEnactrClient(server_url=bad_url, api_token=RAW_API_TOKEN)

    with EnactrClient(server_url=bad_url, api_token=RAW_API_TOKEN, allow_insecure_http=True) as sc:
        assert sc._server_url == bad_url.rstrip("/")
    async with AsyncEnactrClient(
        server_url=bad_url, api_token=RAW_API_TOKEN, allow_insecure_http=True
    ) as ac:
        assert ac._server_url == bad_url.rstrip("/")


@pytest.mark.parametrize(
    "malformed_url",
    [
        "",
        "   ",
        "ftp://example.com",
        "ws://localhost:8080",
        "file:///etc/passwd",
        "not-a-url",
        "http://",
        "https://",
        "://missing-scheme",
        "http://[::1",
        "https://api.enactr.io:badport",
        "https://api.enactr.io:99999",
    ],
)
def test_client_rejects_malformed_and_unsupported_scheme_urls(malformed_url: str) -> None:
    with pytest.raises(ConfigError):
        EnactrClient(server_url=malformed_url, api_token=RAW_API_TOKEN)
    with pytest.raises(ConfigError):
        AsyncEnactrClient(server_url=malformed_url, api_token=RAW_API_TOKEN)


# ---------------------------------------------------------------------------
# 2. Auth Config Validation & with_workspace Immutability
# ---------------------------------------------------------------------------


@pytest.mark.parametrize("bad_token", ["", "   ", "\t\n"])
def test_empty_api_token_rejected(bad_token: str) -> None:
    with pytest.raises(ConfigError):
        EnactrClient(server_url="https://api.enactr.io", api_token=bad_token)
    with pytest.raises(ConfigError):
        AsyncEnactrClient(server_url="https://api.enactr.io", api_token=bad_token)


async def test_from_env_validation_and_mutual_exclusion() -> None:
    # Missing server URL
    for env in ({}, {"ENACTR_TOKEN": RAW_API_TOKEN}, {"ENACTR_SERVER_URL": "  ", "ENACTR_TOKEN": RAW_API_TOKEN}):
        with pytest.raises(ConfigError):
            EnactrClient.from_env(env=env)
        with pytest.raises(ConfigError):
            AsyncEnactrClient.from_env(env=env)

    # Missing or empty token
    for env in (
        {"ENACTR_SERVER_URL": "https://api.enactr.io"},
        {"ENACTR_SERVER_URL": "https://api.enactr.io", "ENACTR_TOKEN": "   "},
    ):
        with pytest.raises(ConfigError):
            EnactrClient.from_env(env=env)
        with pytest.raises(ConfigError):
            AsyncEnactrClient.from_env(env=env)

    # Mutual exclusion: ENACTR_TOKEN + ENACTR_ACTION_TOKEN both set
    both = {
        "ENACTR_SERVER_URL": "https://api.enactr.io",
        "ENACTR_TOKEN": RAW_API_TOKEN,
        "ENACTR_ACTION_TOKEN": RAW_ACTION_TOKEN,
    }
    with pytest.raises(ConfigError):
        EnactrClient.from_env(env=both)
    with pytest.raises(ConfigError):
        AsyncEnactrClient.from_env(env=both)

    # Valid env with workspace + explicit workspace override
    good = {
        "ENACTR_SERVER_URL": "https://api.enactr.io/",
        "ENACTR_TOKEN": RAW_API_TOKEN,
        "ENACTR_WORKSPACE": "  acme  ",
    }
    with EnactrClient.from_env(env=good) as sc:
        assert sc._server_url == "https://api.enactr.io"
        assert sc._workspace == "acme"
    with EnactrClient.from_env(env=good, workspace="override") as sc2:
        assert sc2._workspace == "override"
    async with AsyncEnactrClient.from_env(env=good) as ac:
        assert ac._server_url == "https://api.enactr.io"
        assert ac._workspace == "acme"
    async with AsyncEnactrClient.from_env(env=good, workspace="override") as ac2:
        assert ac2._workspace == "override"


async def test_with_workspace_immutability_sync_and_async() -> None:
    with EnactrClient(server_url="https://api.enactr.io", api_token=RAW_API_TOKEN) as root:
        assert root._workspace is None
        ws_a = root.with_workspace("acme")
        ws_b = ws_a.with_workspace("  beta  ")
        ws_cleared = ws_b.with_workspace(None)
        ws_blank = ws_b.with_workspace("   ")

        assert root._workspace is None
        assert root._transport._workspace is None
        assert ws_a._workspace == "acme"
        assert ws_a._transport._workspace == "acme"
        assert ws_b._workspace == "beta"
        assert ws_b._transport._workspace == "beta"
        assert ws_cleared._workspace is None
        assert ws_blank._workspace is None

        # Shares connection pool and auth cache; child close() must not close parent's httpx.Client.
        assert ws_a._http is root._http
        assert ws_a._auth is root._auth
        assert ws_a._owns_http is False
        ws_a.close()
        assert not root._http.is_closed

    async with AsyncEnactrClient(server_url="https://api.enactr.io", api_token=RAW_API_TOKEN) as aroot:
        assert aroot._workspace is None
        aws_a = aroot.with_workspace("acme")
        aws_b = aws_a.with_workspace("  beta  ")
        aws_cleared = aws_b.with_workspace(None)
        aws_blank = aws_b.with_workspace("   ")

        assert aroot._workspace is None
        assert aroot._transport._workspace is None
        assert aws_a._workspace == "acme"
        assert aws_a._transport._workspace == "acme"
        assert aws_b._workspace == "beta"
        assert aws_b._transport._workspace == "beta"
        assert aws_cleared._workspace is None
        assert aws_blank._workspace is None
        assert aws_a._http is aroot._http
        assert aws_a._auth is aroot._auth
        assert aws_a._owns_http is False
        await aws_a.aclose()
        assert not aroot._http.is_closed


# ---------------------------------------------------------------------------
# 3. Credential Redaction & Pure Auth Math
# ---------------------------------------------------------------------------


async def test_credential_redaction_everywhere() -> None:
    tok = RedactedToken(RAW_API_TOKEN)
    assert repr(tok) == "[REDACTED]"
    assert str(tok) == "[REDACTED]"
    assert bool(tok) is True
    assert bool(RedactedToken("")) is False
    assert tok.expose() == RAW_API_TOKEN
    assert tok == RedactedToken(RAW_API_TOKEN)
    assert tok != RedactedToken("different")
    assert (tok == RAW_API_TOKEN) is False

    sp = StaticTokenProvider(RAW_ACTION_TOKEN)
    asp = AsyncStaticTokenProvider(RAW_ACTION_TOKEN)
    assert RAW_ACTION_TOKEN not in repr(sp) and RAW_ACTION_TOKEN not in str(sp)
    assert RAW_ACTION_TOKEN not in repr(asp) and RAW_ACTION_TOKEN not in str(asp)
    assert sp.supports_refresh is False and asp.supports_refresh is False
    assert sp.get_token() == (RedactedToken(RAW_ACTION_TOKEN), 0)
    assert await asp.get_token() == (RedactedToken(RAW_ACTION_TOKEN), 0)
    with pytest.raises(UnauthenticatedError):
        sp.force_refresh(0)
    with pytest.raises(UnauthenticatedError):
        await asp.force_refresh(0)
    with pytest.raises(ConfigError):
        StaticTokenProvider("   ")
    with pytest.raises(ConfigError):
        AsyncStaticTokenProvider("")

    secret_value = "TOP_SECRET_VALUE_MUST_NEVER_APPEAR_IN_LOGS_OR_ERRORS"
    with EnactrClient(server_url="https://api.enactr.io", api_token=RAW_API_TOKEN, workspace="acme") as sc:
        for rendered in (repr(sc), str(sc), repr(sc._auth), str(sc._auth), repr(sc._transport)):
            assert RAW_API_TOKEN not in rendered
        with pytest.raises(InvalidArgumentError) as exc_info:
            sc.secrets.put("BIG_SECRET", secret_value + ("x" * MAX_SECRET_OR_VARIABLE_BYTES))
        assert secret_value not in str(exc_info.value)
        assert secret_value not in repr(exc_info.value)

    async with AsyncEnactrClient(server_url="https://api.enactr.io", api_token=RAW_API_TOKEN) as ac:
        for rendered in (repr(ac), str(ac), repr(ac._auth), str(ac._auth), repr(ac._transport)):
            assert RAW_API_TOKEN not in rendered
        with pytest.raises(InvalidArgumentError) as exc_info:
            await ac.secrets.put("BIG_SECRET", (secret_value + ("x" * MAX_SECRET_OR_VARIABLE_BYTES)).encode())
        assert secret_value not in str(exc_info.value)
        assert secret_value not in repr(exc_info.value)


def test_pure_auth_timing_and_retry_helpers() -> None:
    assert compute_refresh_at(1000.0, 900.0) == 1780.0
    assert compute_refresh_at(1000.0, 120.0) == 1060.0
    assert compute_refresh_at(1000.0, 60.0) == 1030.0
    assert compute_refresh_at(1000.0, 0.0) == 1000.0
    assert compute_refresh_at(1000.0, -5.0) == 1000.0

    assert compute_retry_delay(1, retry_after=1.25, cap=2.0) == 1.25
    assert compute_retry_delay(1, retry_after=10.0, cap=2.0) == 10.0
    assert compute_retry_delay(1, retry_after=10.0, cap=2.0, max_delay=5.0) == 5.0
    assert compute_retry_delay(1, retry_after=float("nan"), cap=2.0) == 0.0
    for attempt in (1, 2, 3, 5):
        delay = compute_retry_delay(attempt, cap=2.0)
        assert 0.0 <= delay <= 2.0
        bounded = compute_retry_delay(attempt, cap=2.0, max_delay=0.1)
        assert 0.0 <= bounded <= 0.1

    assert parse_retry_after(httpx.Response(429, headers={"Retry-After": "1.5"})) == 1.5
    assert parse_retry_after(httpx.Response(429, headers={"Retry-After": "-2"})) == 0.0
    assert parse_retry_after(httpx.Response(429, headers={"Retry-After": "nan"})) is None
    assert parse_retry_after(httpx.Response(429, headers={"Retry-After": "inf"})) is None
    assert parse_retry_after(httpx.Response(429, headers={"Retry-After": "not-a-date"})) is None
    ref_now = datetime(2026, 10, 21, 7, 27, 50, tzinfo=timezone.utc)
    assert (
        parse_retry_after(
            httpx.Response(429, headers={"Retry-After": "Wed, 21 Oct 2026 07:28:00 GMT"}),
            now=ref_now,
        )
        == 10.0
    )
    assert (
        parse_retry_after(
            httpx.Response(429, headers={"Retry-After": "Wed, 21 Oct 2026 07:27:00 GMT"}),
            now=ref_now,
        )
        == 0.0
    )
    assert parse_retry_after(httpx.Response(429)) is None

    # parse_exchange_response rejects bool and non-finite expires_in
    for bad_body in (
        b'{"access_token":"tok","expires_in":true}',
        b'{"access_token":"tok","expires_in":false}',
        b'{"access_token":"tok","expires_in":NaN}',
        b'{"access_token":"tok","expires_in":Infinity}',
    ):
        with pytest.raises(UnavailableError):
            parse_exchange_response(httpx.Response(200, content=bad_body))


# ---------------------------------------------------------------------------
# 4. Pure Local Payload Bound Validations (Sync + Async, Zero Network)
# ---------------------------------------------------------------------------


def test_boundary_validators_accept_exact_limits() -> None:
    assert len(validate_secret_payload("API_KEY", "a" * MAX_SECRET_OR_VARIABLE_BYTES)) == MAX_SECRET_OR_VARIABLE_BYTES
    assert len(validate_secret_payload("API_KEY", b"b" * MAX_SECRET_OR_VARIABLE_BYTES)) == MAX_SECRET_OR_VARIABLE_BYTES
    validate_variable_payload("VAR_EMPTY", "")
    validate_variable_payload("VAR_MAX", "v" * MAX_SECRET_OR_VARIABLE_BYTES)
    validate_metadata_key("a")
    validate_metadata_key("release.digest_v1-rc2")
    validate_metadata_key("a" * 255)
    validate_metadata_value("")
    validate_metadata_value("m" * MAX_METADATA_VALUE_BYTES)
    validate_flow_ref("enactr://ops/deploy")
    validate_run_number(1)
    validate_run_number(999_999)


async def test_client_side_payload_bounds_sync_and_async() -> None:
    bad_meta_keys = ["", ".dot", "-dash", "_under", "has space", "a/b", "a:b", "k" * 256, "valid_key\n"]
    bad_flow_refs = ["", "   ", "\t"]
    bad_run_numbers = [0, -1, -42, True, False]

    with EnactrClient(server_url="https://api.enactr.io", api_token=RAW_API_TOKEN) as sc:
        # Secrets
        for name, val in [
            ("", "ok"),
            ("   ", "ok"),
            ("EMPTY_STR", ""),
            ("EMPTY_BYTES", b""),
            ("BIG_STR", "x" * (MAX_SECRET_OR_VARIABLE_BYTES + 1)),
            ("BIG_BYTES", b"x" * (MAX_SECRET_OR_VARIABLE_BYTES + 1)),
            ("BIG_UTF8", "é" * (MAX_SECRET_OR_VARIABLE_BYTES // 2 + 1)),
            ("BAD_UTF8", b"\xff\xfe\xfd"),
        ]:
            with pytest.raises(InvalidArgumentError):
                sc.secrets.put(name, val)

        # Variables
        for name, val in [
            ("", "ok"),
            ("  ", "ok"),
            ("BIG_VAR", "v" * (MAX_SECRET_OR_VARIABLE_BYTES + 1)),
            ("BIG_VAR_UTF8", "é" * (MAX_SECRET_OR_VARIABLE_BYTES // 2 + 1)),
        ]:
            with pytest.raises(InvalidArgumentError):
                sc.variables.put(name, val)

        # Metadata keys & values
        for bad_key in bad_meta_keys:
            with pytest.raises(InvalidArgumentError):
                sc.metadata.get("enactr://ops/app", bad_key)
            with pytest.raises(InvalidArgumentError):
                sc.metadata.delete("enactr://ops/app", bad_key)
        with pytest.raises(InvalidArgumentError):
            validate_metadata_value("x" * (MAX_METADATA_VALUE_BYTES + 1))
        with pytest.raises(InvalidArgumentError):
            validate_metadata_value("é" * (MAX_METADATA_VALUE_BYTES // 2 + 1))
        with pytest.raises(InvalidArgumentError):
            validate_metadata_value("has\x00nul")
        with pytest.raises(InvalidArgumentError):
            validate_metadata_value("lone\ud800surrogate")
        with pytest.raises(InvalidArgumentError):
            validate_secret_payload("SURROGATE_SEC", "lone\ud800surrogate")
        with pytest.raises(InvalidArgumentError):
            validate_variable_payload("SURROGATE_VAR", "lone\ud800surrogate")

        # Empty flow_ref across flows, runs, metadata
        for bad_ref in bad_flow_refs:
            with pytest.raises(InvalidArgumentError):
                sc.flows.get(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.flows.put(bad_ref, "actions:\n  - command: echo hi\n")
            with pytest.raises(InvalidArgumentError):
                sc.flows.get_source(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.flows.delete(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.flows.disable(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.flows.enable(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.runs.create(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.runs.get_dispatch_inputs(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.runs.get(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                sc.runs.wait(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                sc.runs.cancel(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                sc.runs.retry(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                sc.metadata.get(bad_ref, "release.digest")
            with pytest.raises(InvalidArgumentError):
                sc.metadata.list(bad_ref)
            with pytest.raises(InvalidArgumentError):
                sc.metadata.delete(bad_ref, "release.digest")

        # Invalid run_number
        for bad_num in bad_run_numbers:
            with pytest.raises(InvalidArgumentError):
                sc.runs.get("enactr://ops/app", bad_num)
            with pytest.raises(InvalidArgumentError):
                sc.runs.wait("enactr://ops/app", bad_num)
            with pytest.raises(InvalidArgumentError):
                sc.runs.cancel("enactr://ops/app", bad_num)
            with pytest.raises(InvalidArgumentError):
                sc.runs.retry("enactr://ops/app", bad_num)

        # Offline Flow validation on flows.put
        with pytest.raises(FlowValidationError):
            sc.flows.put("enactr://ops/app", Flow())

    async with AsyncEnactrClient(server_url="https://api.enactr.io", api_token=RAW_API_TOKEN) as ac:
        for name, val in [
            ("", "ok"),
            ("EMPTY_STR", ""),
            ("EMPTY_BYTES", b""),
            ("BIG_STR", "x" * (MAX_SECRET_OR_VARIABLE_BYTES + 1)),
            ("BIG_BYTES", b"x" * (MAX_SECRET_OR_VARIABLE_BYTES + 1)),
            ("BAD_UTF8", b"\x80\x81"),
        ]:
            with pytest.raises(InvalidArgumentError):
                await ac.secrets.put(name, val)

        for name, val in [("", "ok"), ("BIG_VAR", "v" * (MAX_SECRET_OR_VARIABLE_BYTES + 1))]:
            with pytest.raises(InvalidArgumentError):
                await ac.variables.put(name, val)

        for bad_key in bad_meta_keys:
            with pytest.raises(InvalidArgumentError):
                await ac.metadata.get("enactr://ops/app", bad_key)
            with pytest.raises(InvalidArgumentError):
                await ac.metadata.delete("enactr://ops/app", bad_key)

        for bad_ref in bad_flow_refs:
            with pytest.raises(InvalidArgumentError):
                await ac.flows.get(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.flows.put(bad_ref, "actions:\n  - command: echo hi\n")
            with pytest.raises(InvalidArgumentError):
                await ac.flows.get_source(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.flows.delete(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.flows.disable(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.flows.enable(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.create(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.get_dispatch_inputs(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.get(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.wait(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.cancel(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.retry(bad_ref, 1)
            with pytest.raises(InvalidArgumentError):
                await ac.metadata.get(bad_ref, "release.digest")
            with pytest.raises(InvalidArgumentError):
                await ac.metadata.list(bad_ref)
            with pytest.raises(InvalidArgumentError):
                await ac.metadata.delete(bad_ref, "release.digest")

        for bad_num in bad_run_numbers:
            with pytest.raises(InvalidArgumentError):
                await ac.runs.get("enactr://ops/app", bad_num)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.wait("enactr://ops/app", bad_num)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.cancel("enactr://ops/app", bad_num)
            with pytest.raises(InvalidArgumentError):
                await ac.runs.retry("enactr://ops/app", bad_num)

        with pytest.raises(FlowValidationError):
            await ac.flows.put("enactr://ops/app", Flow())


# ---------------------------------------------------------------------------
# 5. Error Hierarchy & ConnectRPC Error Mapping
# ---------------------------------------------------------------------------


def test_error_hierarchy_and_connect_mapping() -> None:
    expected_classes = [
        (ConfigError, "config_error"),
        (UnauthenticatedError, "unauthenticated"),
        (PermissionDeniedError, "permission_denied"),
        (NotFoundError, "not_found"),
        (InvalidArgumentError, "invalid_argument"),
        (FailedPreconditionError, "failed_precondition"),
        (ResourceExhaustedError, "resource_exhausted"),
        (UnavailableError, "unavailable"),
        (FlowValidationError, "flow_validation_error"),
        (EnactrError, "unknown"),
    ]
    for cls, default_code in expected_classes:
        err = cls("something broke", details=[{"reason": "test"}])
        assert isinstance(err, EnactrError)
        assert isinstance(err, Exception)
        assert err.code == default_code
        assert err.message == "something broke"
        assert err.details == [{"reason": "test"}]
        assert str(err) == f"{default_code}: something broke"
        assert cls.__name__ in repr(err)

    # Every Connect code mapping
    for code, cls in CONNECT_CODE_TO_ERROR.items():
        err = error_from_connect(f"  {code.upper()}  ", "detail msg", details={"k": "v"})
        assert type(err) is cls
        assert err.code == code
        assert err.message == "detail msg"
        assert err.details == {"k": "v"}

    # Unknown Connect codes fall back to base EnactrError
    for code in ("internal", "aborted", "canceled", "unimplemented", ""):
        err = error_from_connect(code, "boom")
        assert type(err) is EnactrError
        assert err.code == (code or "unknown")

    # HTTP status -> Connect code -> EnactrError (with JSON body, empty body, malformed body)
    err, code = error_from_http_response(
        404, b'{"code":"not_found","message":"flow missing","details":[{"type":"info"}]}'
    )
    assert type(err) is NotFoundError
    assert code == "not_found"
    assert err.message == "flow missing"
    assert err.details == [{"type": "info"}]

    # Connect JSON code takes precedence over HTTP status fallback
    err2, code2 = error_from_http_response(
        400, b'{"code":"failed_precondition","message":"flow disabled"}'
    )
    assert type(err2) is FailedPreconditionError and code2 == "failed_precondition"

    # Fallback when body is empty, non-JSON, or invalid UTF-8
    for status, expected_code in HTTP_STATUS_TO_CONNECT_CODE.items():
        for raw_body in (b"", b"plain text error", b"\xff\xfe"):
            e, c = error_from_http_response(status, raw_body)
            assert c == expected_code
            assert type(e) is CONNECT_CODE_TO_ERROR.get(expected_code, EnactrError)

    # Unmapped HTTP status
    e_unk, c_unk = error_from_http_response(418, b"")
    assert type(e_unk) is EnactrError and c_unk == "unknown"


# ---------------------------------------------------------------------------
# 6. Generated Protobuf Binary Round-Trip (All 31 Public RPCs + Presence)
# ---------------------------------------------------------------------------


def _rt(msg):
    """Real binary protobuf round-trip: SerializeToString -> ParseFromString."""
    raw = msg.SerializeToString()
    parsed = type(msg)()
    parsed.ParseFromString(raw)
    assert parsed == msg
    return parsed


def _ts(seconds: int, nanos: int = 0) -> ProtoTimestamp:
    return ProtoTimestamp(seconds=seconds, nanos=nanos)


def _sample_flow_proto() -> flow_pb2.Flow:
    return flow_pb2.Flow(
        id="flow-1",
        workspace_id="ws-1",
        flow_ref="enactr://ops/release",
        source="enactr",
        owner="acme",
        repo="payments",
        path="ops/release.yaml",
        file="release.yaml",
        display_name="Payments Release",
        state="active",
        on_default_branch=True,
        concurrency=2,
        health=flow_pb2.FLOW_HEALTH_PASSING,
        last_run_number=42,
        last_run_at=_ts(1_700_000_000, 500_000_000),
        scheduled=True,
        next_scheduled_at=_ts(1_700_003_600),
        created_at=_ts(1_690_000_000),
        updated_at=_ts(1_700_000_100),
    )


def _sample_run_proto() -> run_pb2.Run:
    return run_pb2.Run(
        id="run-1",
        flow_id="flow-1",
        number=42,
        attempt=2,
        state="running",
        is_terminal=False,
        event_name="push",
        event_action="opened",
        ref="refs/heads/main",
        ref_name="main",
        ref_type="branch",
        sha="deadbeef",
        message="Release v1.2.3",
        definition_sha="cafebabe",
        definition_blob_sha="feedface",
        head_ref="feat/x",
        base_ref="main",
        head_sha="1234abcd",
        pull_request_number=77,
        head_repository="acme/payments",
        actor="alice",
        triggering_actor="bob",
        trusted=True,
        inputs={"env": "prod"},
        trigger_id="trig-1",
        triggered_at=_ts(1_700_000_001),
        env={"CI": "true"},
        meta_data={"release": "v1.2.3"},
        created_at=_ts(1_700_000_002),
        started_at=_ts(1_700_000_003),
        finished_at=_ts(1_700_000_099),
        actor_user_id="user-1",
        triggering_actor_user_id="user-2",
    )


def _sample_action_proto() -> run_pb2.Action:
    return run_pb2.Action(
        id="act-1",
        run_id="run-1",
        key="deploy",
        label="Deploy payments",
        action_type="command",
        state="blocked",
        command="helm upgrade --install payments ./chart",
        image="alpine:3.21",
        agent_query={"cluster": "prod"},
        env={"APP_ENV": "prod"},
        depends_on=["build"],
        parent_group_id="grp-1",
        sort_order=3,
        exit_code=0,
        agent_id="agent-1",
        retry_count=1,
        max_retries=3,
        parallelism=2,
        parallel_index=0,
        priority=10,
        created_at=_ts(1_700_000_010),
        started_at=_ts(1_700_000_011),
        finished_at=_ts(1_700_000_050),
        is_terminal=False,
        generated_by_action_id="act-gen",
        timeout=ProtoDuration(seconds=900, nanos=500_000_000),
        environment_variables={"KUBE_NS": "prod"},
        prompt="Approve deploy?",
        input_fields=[
            run_pb2.DispatchInput(
                name="ticket",
                type="string",
                description="Change ticket",
                required=True,
                default="CHG-1",
                options=["CHG-1", "CHG-2"],
            )
        ],
        matrix_values={"region": "us-east-1"},
        error_type="",
        error_reason="",
        resources=common_pb2.Resources(cpu="4", memory="8Gi"),
    )


def test_protobuf_roundtrip_all_31_public_rpcs_and_converters() -> None:
    flow_msg = _sample_flow_proto()
    run_msg = _sample_run_proto()
    action_msg = _sample_action_proto()
    ann_msg = run_pb2.Annotation(
        id="ann-1", run_id="run-1", action_id="act-1", style="info", body="hello", created_at=_ts(1_700_000_020)
    )
    meta_msg = metadata_pb2.Metadata(
        flow_id="flow-1",
        scope="branch:main",
        key="release.digest",
        value="sha256:abc",
        run_id="run-1",
        action_id="act-1",
        created_at=_ts(1_700_000_030),
        updated_at=_ts(1_700_000_031),
    )
    sec_msg = secret_pb2.WorkspaceSecret(
        id="sec-1",
        name="API_KEY",
        workspace_id="ws-1",
        created_by="user-1",
        created_at=_ts(1_700_000_040),
        updated_at=_ts(1_700_000_041),
    )
    sec_ev_msg = secret_pb2.WorkspaceSecretEvent(
        id=50,
        event_type="accessed",
        secret_names=["API_KEY", "DB_PASS"],
        actor_id="user-1",
        action_id="act-1",
        run_id="run-1",
        created_at=_ts(1_700_000_042),
        actor_display="alice",
        flow_name="Payments Release",
        run_number=42,
        action_label="Deploy payments",
    )
    var_msg = variable_pb2.WorkspaceVariable(
        id="var-1",
        name="REGION",
        value="us-east-1",
        workspace_id="ws-1",
        created_by="user-1",
        created_at=_ts(1_700_000_050),
        updated_at=_ts(1_700_000_051),
    )
    graph_msg = run_pb2.ActionGraph(
        entries=[
            run_pb2.ActionGraphEntry(
                kind=run_pb2.ACTION_GRAPH_ENTRY_KIND_ACTION,
                level=1,
                action=action_msg,
                fanout_kind=run_pb2.ACTION_GRAPH_FANOUT_KIND_MATRIX,
                aggregate_state="running",
                aggregate_started_at=_ts(1_700_000_011),
                aggregate_finished_at=_ts(1_700_000_050),
                count=2,
                label="Deploy payments",
            )
        ]
    )

    # All 31 public RPC (request, response) pairs:
    # 7 FlowService + 11 RunService + 3 MetadataService + 4 SecretService + 4 VariableService + 2 ActionContextService
    rpc_pairs = [
        # FlowService (7)
        (
            flow_pb2.PutFlowRequest(flow_ref="enactr://ops/release", content="actions:\n  - command: echo hi\n"),
            flow_pb2.PutFlowResponse(flow=flow_msg, sha="sha1"),
        ),
        (
            flow_pb2.GetFlowSourceRequest(flow_ref="enactr://ops/release"),
            flow_pb2.GetFlowSourceResponse(content="actions:\n  - command: echo hi\n", sha="sha1"),
        ),
        (
            flow_pb2.DeleteFlowRequest(flow_ref="enactr://ops/release"),
            flow_pb2.DeleteFlowResponse(),
        ),
        (
            flow_pb2.DisableFlowRequest(flow_ref="enactr://ops/release", reason="maintenance"),
            flow_pb2.DisableFlowResponse(flow=flow_msg),
        ),
        (
            flow_pb2.EnableFlowRequest(flow_ref="enactr://ops/release"),
            flow_pb2.EnableFlowResponse(flow=flow_msg),
        ),
        (
            flow_pb2.GetFlowRequest(flow_ref="enactr://ops/release"),
            flow_pb2.GetFlowResponse(flow=flow_msg),
        ),
        (
            flow_pb2.ListFlowsRequest(
                page_size=20,
                page_token="tok-1",
                query="payments",
                health=[flow_pb2.FLOW_HEALTH_PASSING, flow_pb2.FLOW_HEALTH_BLOCKED],
                idle_days=7,
                sort=flow_pb2.FLOW_SORT_LAST_RUN,
                repository_ref="github://acme/payments",
            ),
            flow_pb2.ListFlowsResponse(
                flows=[flow_msg],
                next_page_token="tok-2",
                total_count=1,
            ),
        ),
        # RunService (11)
        (
            run_pb2.CreateRunRequest(
                flow_ref="enactr://ops/release",
                ref="main",
                inputs={"env": "prod"},
                env={"CI": "1"},
                meta_data={"tag": "v1"},
            ),
            run_pb2.CreateRunResponse(run=run_msg),
        ),
        (
            run_pb2.GetDispatchInputsRequest(flow_ref="enactr://ops/release", ref="main"),
            run_pb2.GetDispatchInputsResponse(
                ref="refs/heads/main",
                ref_type="branch",
                sha="deadbeef",
                inputs=[
                    run_pb2.DispatchInput(
                        name="env",
                        type="choice",
                        description="Target",
                        required=True,
                        default="staging",
                        options=["staging", "prod"],
                    )
                ],
            ),
        ),
        (
            run_pb2.GetRunRequest(flow_ref="enactr://ops/release", run_number=42),
            run_pb2.GetRunResponse(
                run=run_msg,
                graph=graph_msg,
                commit_url="https://github.com/acme/payments/commit/deadbeef",
                head_commit_url="https://github.com/acme/payments/commit/1234abcd",
                pull_request_url="https://github.com/acme/payments/pull/77",
                superseded_action_ids={"old-1": "act-1"},
                annotations=[ann_msg],
            ),
        ),
        (
            run_pb2.ListRunsRequest(flow_ref="enactr://ops/release", state="running", page_size=10, page_token="p1"),
            run_pb2.ListRunsResponse(runs=[run_msg], next_page_token="p2"),
        ),
        (
            run_pb2.CancelRunRequest(flow_ref="enactr://ops/release", run_number=42),
            run_pb2.CancelRunResponse(run=run_msg),
        ),
        (
            run_pb2.RetryRunRequest(flow_ref="enactr://ops/release", run_number=42, failed_only=True),
            run_pb2.RetryRunResponse(run=run_msg),
        ),
        (
            run_pb2.ApproveRunRequest(run_ref="enactr://ops/release#42"),
            run_pb2.ApproveRunResponse(run=run_msg),
        ),
        (
            run_pb2.UnblockActionRequest(action_id="act-1", fields={"ticket": "CHG-123"}),
            run_pb2.UnblockActionResponse(action=action_msg),
        ),
        (
            run_pb2.SetMetaDataRequest(run_id="run-1", key="build.sha", value="deadbeef"),
            run_pb2.SetMetaDataResponse(),
        ),
        (
            run_pb2.GetMetaDataRequest(run_id="run-1", key="build.sha"),
            run_pb2.GetMetaDataResponse(value="deadbeef"),
        ),
        (
            run_pb2.CreateAnnotationRequest(run_id="run-1", action_id="act-1", style="info", body="hello"),
            run_pb2.CreateAnnotationResponse(annotation=ann_msg),
        ),
        # MetadataService (3)
        (
            metadata_pb2.GetMetadataRequest(flow_ref="enactr://ops/release", scope="branch:main", key="release.digest"),
            metadata_pb2.GetMetadataResponse(metadata=meta_msg),
        ),
        (
            metadata_pb2.ListMetadataRequest(flow_ref="enactr://ops/release", scope="branch:main"),
            metadata_pb2.ListMetadataResponse(metadata=[meta_msg]),
        ),
        (
            metadata_pb2.DeleteMetadataRequest(flow_ref="enactr://ops/release", scope="branch:main", key="release.digest"),
            metadata_pb2.DeleteMetadataResponse(),
        ),
        # SecretService (4)
        (
            secret_pb2.PutSecretRequest(name="API_KEY", value=b"super-secret-bytes"),
            secret_pb2.PutSecretResponse(secret=sec_msg),
        ),
        (
            secret_pb2.ListSecretsRequest(),
            secret_pb2.ListSecretsResponse(secrets=[sec_msg]),
        ),
        (
            secret_pb2.DeleteSecretRequest(name="API_KEY"),
            secret_pb2.DeleteSecretResponse(),
        ),
        (
            secret_pb2.ListSecretEventsRequest(name="API_KEY", limit=25, before_id=100),
            secret_pb2.ListSecretEventsResponse(events=[sec_ev_msg]),
        ),
        # VariableService (4)
        (
            variable_pb2.PutVariableRequest(name="REGION", value="us-east-1"),
            variable_pb2.PutVariableResponse(variable=var_msg),
        ),
        (
            variable_pb2.GetVariableRequest(name="REGION"),
            variable_pb2.GetVariableResponse(variable=var_msg),
        ),
        (
            variable_pb2.ListVariablesRequest(),
            variable_pb2.ListVariablesResponse(variables=[var_msg]),
        ),
        (
            variable_pb2.DeleteVariableRequest(name="REGION"),
            variable_pb2.DeleteVariableResponse(),
        ),
        # ActionContextService (2)
        (
            action_context_pb2.UploadActionsRequest(
                run_id="run-1", action_id="act-1", actions_yaml="actions:\n  - key: s1\n    command: echo hi\n"
            ),
            action_context_pb2.UploadActionsResponse(actions_created=1, inserted_actions=[action_msg]),
        ),
        (
            action_context_pb2.SetMetadataRequest(key="release.digest", value="sha256:abc"),
            action_context_pb2.SetMetadataResponse(metadata=meta_msg),
        ),
    ]
    assert len(rpc_pairs) == 31

    for req, resp in rpc_pairs:
        _rt(req)
        _rt(resp)

    # Also verify Resources standalone round-trip
    res_rt = _rt(common_pb2.Resources(cpu="2", memory="4Gi"))
    assert resources_from_proto(res_rt, True) is not None
    assert resources_from_proto(res_rt, False) is None

    # Verify domain converters preserve fields, timestamps, durations, enums, and maps
    flow_info = flow_from_proto(_rt(flow_msg))
    assert flow_info.health is FlowHealth.PASSING
    assert flow_info.last_run_at == datetime.fromtimestamp(1_700_000_000.5, tz=timezone.utc)
    assert FlowSort(flow_pb2.FLOW_SORT_LAST_RUN) is FlowSort.LAST_RUN

    run_obj = run_from_proto(_rt(run_msg))
    assert run_obj.inputs == {"env": "prod"} and run_obj.meta_data == {"release": "v1.2.3"}
    assert run_obj.started_at == datetime.fromtimestamp(1_700_000_003, tz=timezone.utc)

    act_obj = action_from_proto(_rt(action_msg))
    assert act_obj.timeout == timedelta(seconds=900, microseconds=500_000)
    assert act_obj.resources is not None and act_obj.resources.cpu == "4" and act_obj.resources.memory == "8Gi"
    assert act_obj.input_fields[0].options == ["CHG-1", "CHG-2"]
    assert dispatch_input_from_proto(_rt(action_msg.input_fields[0])).name == "ticket"

    snap = run_snapshot_from_proto(_rt(rpc_pairs[9][1]))
    assert snap.graph.entries[0].kind is ActionGraphEntryKind.ACTION
    assert snap.graph.entries[0].fanout_kind is ActionGraphFanoutKind.MATRIX
    assert snap.superseded_action_ids == {"old-1": "act-1"}
    assert annotation_from_proto(_rt(ann_msg)).body == "hello"

    assert metadata_from_proto(_rt(meta_msg)).scope == "branch:main"
    # Verify unknown proto3 enum values degrade gracefully to UNSPECIFIED & integer timestamp precision
    unknown_flow = flow_pb2.Flow(
        id="flow-unk",
        health=999,
        created_at=_ts(1_700_000_000, 123_456_789),
    )
    parsed_unk_flow = flow_from_proto(unknown_flow)
    assert parsed_unk_flow.health is FlowHealth.UNSPECIFIED
    assert parsed_unk_flow.created_at == datetime(1970, 1, 1, tzinfo=timezone.utc) + timedelta(
        seconds=1_700_000_000, microseconds=123_456
    )

    unknown_graph_resp = run_pb2.GetRunResponse(
        run=run_msg,
        graph=run_pb2.ActionGraph(
            entries=[run_pb2.ActionGraphEntry(kind=999, fanout_kind=888)]
        ),
    )
    parsed_unk_snap = run_snapshot_from_proto(unknown_graph_resp)
    assert parsed_unk_snap.graph.entries[0].kind is ActionGraphEntryKind.UNSPECIFIED
    assert parsed_unk_snap.graph.entries[0].fanout_kind is ActionGraphFanoutKind.UNSPECIFIED
    assert secret_from_proto(_rt(sec_msg)).name == "API_KEY"
    assert secret_event_from_proto(_rt(sec_ev_msg)).secret_names == ["API_KEY", "DB_PASS"]
    assert variable_from_proto(_rt(var_msg)).value == "us-east-1"
    up_res = upload_actions_from_proto(_rt(rpc_pairs[29][1]))
    assert up_res.actions_created == 1 and len(up_res.inserted_actions) == 1


@pytest.mark.parametrize(
    "msg_cls,kwargs",
    [
        (metadata_pb2.GetMetadataRequest, {"flow_ref": "enactr://ops/m", "key": "release.digest"}),
        (metadata_pb2.ListMetadataRequest, {"flow_ref": "enactr://ops/m"}),
        (metadata_pb2.DeleteMetadataRequest, {"flow_ref": "enactr://ops/m", "key": "release.digest"}),
    ],
)
def test_proto3_optional_scope_presence_binary_roundtrip(msg_cls, kwargs) -> None:
    # 1. Unset scope -> HasField("scope") is False before and after binary round-trip
    req_unset = msg_cls(**kwargs)
    assert req_unset.HasField("scope") is False
    rt_unset = _rt(req_unset)
    assert rt_unset.HasField("scope") is False
    assert rt_unset.scope == ""

    # 2. Explicit empty string scope -> HasField("scope") is True and scope == ""
    req_empty = msg_cls(**kwargs, scope="")
    assert req_empty.HasField("scope") is True
    assert req_empty.scope == ""
    rt_empty = _rt(req_empty)
    assert rt_empty.HasField("scope") is True
    assert rt_empty.scope == ""
    assert req_empty.SerializeToString() != req_unset.SerializeToString()

    # 3. Non-empty scope -> HasField("scope") is True and scope == "branch:main"
    req_val = msg_cls(**kwargs, scope="branch:main")
    assert req_val.HasField("scope") is True
    rt_val = _rt(req_val)
    assert rt_val.HasField("scope") is True
    assert rt_val.scope == "branch:main"
