"""Exhaustive zero-mock tests for ActionContext and AsyncActionContext env parsing and local guards."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from enactr import (
    ActionContext,
    AsyncActionContext,
    ConfigError,
    FlowValidationError,
    InvalidArgumentError,
)
from enactr.flow import CommandAction, GroupAction
from enactr.types import MAX_METADATA_VALUE_BYTES

ACTION_TOKEN = "eyJhbGciOiJFUzI1NiJ9.pod_action_jwt_secret_payload.sig789"
API_TOKEN = "en_api_should_collide_with_action_token"


def _full_18_env(url: str = "https://api.enactr.io/") -> dict[str, str]:
    """All 18 canonical ENACTR_* environment variables."""
    return {
        "ENACTR_URL": url,
        "ENACTR_ACTION_TOKEN": ACTION_TOKEN,
        "ENACTR_RUN_ID": "run-uuid-001",
        "ENACTR_RUN_NUMBER": "42",
        "ENACTR_RUN_ATTEMPT": "2",
        "ENACTR_ACTION_ID": "act-uuid-009",
        "ENACTR_ACTION_KEY": "deploy-prod",
        "ENACTR_FLOW_ID": "flow-uuid-007",
        "ENACTR_FLOW_REF": "enactr://ops/payments-release",
        "ENACTR_WORKSPACE": "acme-prod",
        "ENACTR_COMMIT": "deadbeef1234567890",
        "ENACTR_BRANCH": "main",
        "ENACTR_TAG": "v1.4.0",
        "ENACTR_PR_NUMBER": "128",
        "ENACTR_TRUSTED": "true",
        "ENACTR_CACHE_DIR": "/var/cache/enactr",
        "ENACTR_INPUTS": json.dumps({"env": "production", "replicas": 3, "dry_run": False, "force": True, "note": None}),
        "ENACTR_UNBLOCK_INPUTS": json.dumps({"change_ticket": "CHG-9999", "approved_by": "alice"}),
    }


def _minimal_env(url: str = "https://api.enactr.io") -> dict[str, str]:
    return {
        "ENACTR_URL": url,
        "ENACTR_ACTION_TOKEN": ACTION_TOKEN,
    }


# ---------------------------------------------------------------------------
# 1. Exhaustive Parsing of All 18 ENACTR_* Env Vars (Sync + Async)
# ---------------------------------------------------------------------------


async def test_from_env_parses_all_18_env_vars_sync_and_async() -> None:
    env = _full_18_env()

    with ActionContext.from_env(env=env) as ctx:
        assert ctx._server_url == "https://api.enactr.io"
        assert ctx.run_id == "run-uuid-001"
        assert ctx.run_number == 42
        assert ctx.run_attempt == 2
        assert ctx.action_id == "act-uuid-009"
        assert ctx.action_key == "deploy-prod"
        assert ctx.flow_id == "flow-uuid-007"
        assert ctx.flow_ref == "enactr://ops/payments-release"
        assert ctx.workspace == "acme-prod"
        assert ctx.commit == "deadbeef1234567890"
        assert ctx.sha == "deadbeef1234567890"
        assert ctx.branch == "main"
        assert ctx.ref_name == "main"
        assert ctx.tag == "v1.4.0"
        assert ctx.pr_number == 128
        assert ctx.pull_request == 128
        assert ctx.trusted is True
        assert ctx.cache_dir == "/var/cache/enactr"
        assert ctx.inputs == {"env": "production", "replicas": "3", "dry_run": "false", "force": "true", "note": ""}
        assert ctx.unblock_inputs == {"change_ticket": "CHG-9999", "approved_by": "alice"}

        # Defensive copy: mutating returned dicts must not alter stored context state.
        mutated = ctx.inputs
        mutated["env"] = "mutated"
        assert ctx.inputs["env"] == "production"
        mut_unblock = ctx.unblock_inputs
        mut_unblock["change_ticket"] = "MUTATED"
        assert ctx.unblock_inputs["change_ticket"] == "CHG-9999"

    async with AsyncActionContext.from_env(env=env) as actx:
        assert actx._server_url == "https://api.enactr.io"
        assert actx.run_id == "run-uuid-001"
        assert actx.run_number == 42
        assert actx.run_attempt == 2
        assert actx.action_id == "act-uuid-009"
        assert actx.action_key == "deploy-prod"
        assert actx.flow_id == "flow-uuid-007"
        assert actx.flow_ref == "enactr://ops/payments-release"
        assert actx.workspace == "acme-prod"
        assert actx.commit == "deadbeef1234567890"
        assert actx.branch == "main"
        assert actx.tag == "v1.4.0"
        assert actx.pr_number == 128
        assert actx.trusted is True
        assert actx.cache_dir == "/var/cache/enactr"
        assert actx.inputs == {"env": "production", "replicas": "3", "dry_run": "false", "force": "true", "note": ""}
        assert actx.unblock_inputs == {"change_ticket": "CHG-9999", "approved_by": "alice"}


async def test_from_env_defaults_precedence_and_event_file(tmp_path: Path) -> None:
    # Minimal env -> clean defaults
    with ActionContext.from_env(env=_minimal_env()) as ctx:
        assert ctx.run_id == ""
        assert ctx.run_number == 0
        assert ctx.run_attempt == 0
        assert ctx.action_id == ""
        assert ctx.action_key == ""
        assert ctx.flow_id == ""
        assert ctx.flow_ref == ""
        assert ctx.workspace == ""
        assert ctx.commit == ""
        assert ctx.branch == ""
        assert ctx.tag == ""
        assert ctx.pr_number is None
        assert ctx.trusted is False
        assert ctx.cache_dir == ""
        assert ctx.inputs == {}
        assert ctx.unblock_inputs == {}
        assert ctx.event_path is None
        assert ctx.read_event() is None

    # ENACTR_SERVER_URL / ENACTR_SHA / ENACTR_REF_NAME / ENACTR_PULL_REQUEST take precedence over aliases
    event_file = tmp_path / "event.json"
    event_file.write_text(json.dumps({"action": "synchronize", "number": 99}), encoding="utf-8")
    rich_env = {
        **_full_18_env(),
        "ENACTR_SERVER_URL": "https://primary.enactr.io///",
        "ENACTR_SHA": "primary_sha_999",
        "ENACTR_REF_NAME": "release/2.0",
        "ENACTR_PULL_REQUEST": "99",
        "ENACTR_RUN_MESSAGE": "Deploy release",
        "ENACTR_RUN_URL": "https://app.enactr.io/runs/42",
        "ENACTR_LABEL": "Deploy prod",
        "ENACTR_FLOW": "payments",
        "ENACTR_FLOW_SHA": "flowsha123",
        "ENACTR_REF": "refs/heads/release/2.0",
        "ENACTR_REF_TYPE": "branch",
        "ENACTR_EVENT_NAME": "pull_request",
        "ENACTR_EVENT_ACTION": "synchronize",
        "ENACTR_EVENT_PATH": str(event_file),
        "ENACTR_BASE_REF": "main",
        "ENACTR_HEAD_REF": "release/2.0",
        "ENACTR_HEAD_SHA": "headsha456",
        "ENACTR_REPOSITORY": "acme/payments",
        "ENACTR_REPOSITORY_OWNER": "acme",
        "ENACTR_REPOSITORY_ID": "repo-1",
        "ENACTR_REPOSITORY_URL": "https://github.com/acme/payments",
        "ENACTR_REPOSITORY_SSH_URL": "git@github.com:acme/payments.git",
        "ENACTR_ACTOR": "alice",
        "ENACTR_TRIGGERING_ACTOR": "bob",
        "ENACTR_PARALLEL_JOB": "1",
        "ENACTR_PARALLEL_JOB_COUNT": "4",
        "ENACTR_AGENT_ID": "agent-7",
        "ENACTR_AGENT_NAME": "k8s-runner-7",
    }
    async with AsyncActionContext.from_env(env=rich_env) as actx:
        assert actx._server_url == "https://primary.enactr.io"
        assert actx.sha == "primary_sha_999" and actx.commit == "primary_sha_999"
        assert actx.ref_name == "release/2.0" and actx.branch == "release/2.0"
        assert actx.pull_request == 99 and actx.pr_number == 99
        assert actx.run_message == "Deploy release"
        assert actx.run_url == "https://app.enactr.io/runs/42"
        assert actx.label == "Deploy prod"
        assert actx.flow == "payments"
        assert actx.flow_sha == "flowsha123"
        assert actx.ref == "refs/heads/release/2.0"
        assert actx.ref_type == "branch"
        assert actx.event_name == "pull_request"
        assert actx.event_action == "synchronize"
        assert actx.event_path == event_file
        assert actx.read_event() == {"action": "synchronize", "number": 99}
        assert actx.base_ref == "main"
        assert actx.head_ref == "release/2.0"
        assert actx.head_sha == "headsha456"
        assert actx.repository == "acme/payments"
        assert actx.repository_owner == "acme"
        assert actx.repository_id == "repo-1"
        assert actx.repository_url == "https://github.com/acme/payments"
        assert actx.repository_ssh_url == "git@github.com:acme/payments.git"
        assert actx.actor == "alice"
        assert actx.triggering_actor == "bob"
        assert actx.parallel_job == 1
        assert actx.parallel_job_count == 4
        assert actx.agent_id == "agent-7"
        assert actx.agent_name == "k8s-runner-7"

    # Non-object JSON in ENACTR_EVENT_PATH raises ConfigError
    bad_event = tmp_path / "bad_event.json"
    bad_event.write_text("[1, 2, 3]", encoding="utf-8")
    with ActionContext.from_env(env={**_minimal_env(), "ENACTR_EVENT_PATH": str(bad_event)}) as ctx:
        with pytest.raises(ConfigError):
            ctx.read_event()

    # Invalid JSON in ENACTR_EVENT_PATH raises ConfigError
    malformed_event = tmp_path / "malformed_event.json"
    malformed_event.write_text("{not valid json", encoding="utf-8")
    with ActionContext.from_env(
        env={**_minimal_env(), "ENACTR_EVENT_PATH": str(malformed_event)}
    ) as ctx:
        with pytest.raises(ConfigError):
            ctx.read_event()

    # Missing ENACTR_EVENT_PATH file returns None gracefully
    missing_event = tmp_path / "does_not_exist.json"
    with ActionContext.from_env(
        env={**_minimal_env(), "ENACTR_EVENT_PATH": str(missing_event)}
    ) as ctx:
        assert ctx.read_event() is None


@pytest.mark.parametrize(
    ("raw", "expected"),
    [
        ("true", True),
        ("TRUE", True),
        ("1", True),
        ("yes", True),
        ("YES", True),
        ("false", False),
        ("FALSE", False),
        ("0", False),
        ("no", False),
        ("", False),
        ("   ", False),
    ],
)
def test_trusted_boolean_variants(raw: str, expected: bool) -> None:
    with ActionContext.from_env(env={**_minimal_env(), "ENACTR_TRUSTED": raw}) as ctx:
        assert ctx.trusted is expected


# ---------------------------------------------------------------------------
# 2. Missing Required Env Vars, Mutual Exclusion, Malformed JSON, Invalid Ints/Bools
# ---------------------------------------------------------------------------


@pytest.mark.parametrize(
    "bad_env",
    [
        {},
        {"ENACTR_ACTION_TOKEN": ACTION_TOKEN},
        {"ENACTR_URL": "   ", "ENACTR_ACTION_TOKEN": ACTION_TOKEN},
        {"ENACTR_URL": "https://api.enactr.io"},
        {"ENACTR_URL": "https://api.enactr.io", "ENACTR_ACTION_TOKEN": "   "},
        {"ENACTR_URL": "https://api.enactr.io", "ENACTR_ACTION_TOKEN": ACTION_TOKEN, "ENACTR_TOKEN": API_TOKEN},
    ],
)
def test_from_env_rejects_missing_or_conflicting_credentials(bad_env: dict[str, str]) -> None:
    with pytest.raises(ConfigError):
        ActionContext.from_env(env=bad_env)
    with pytest.raises(ConfigError):
        AsyncActionContext.from_env(env=bad_env)


@pytest.mark.parametrize("var_name", ["ENACTR_INPUTS", "ENACTR_UNBLOCK_INPUTS"])
@pytest.mark.parametrize("bad_json", ["{not-json", "[1, 2, 3]", '"just-a-string"', "42", "true", "null"])
def test_from_env_rejects_malformed_or_non_object_json(var_name: str, bad_json: str) -> None:
    env = {**_minimal_env(), var_name: bad_json}
    with pytest.raises(ConfigError):
        ActionContext.from_env(env=env)
    with pytest.raises(ConfigError):
        AsyncActionContext.from_env(env=env)


@pytest.mark.parametrize(
    "var_name",
    [
        "ENACTR_RUN_NUMBER",
        "ENACTR_RUN_ATTEMPT",
        "ENACTR_PR_NUMBER",
        "ENACTR_PULL_REQUEST",
        "ENACTR_PARALLEL_JOB",
        "ENACTR_PARALLEL_JOB_COUNT",
    ],
)
@pytest.mark.parametrize("bad_int", ["abc", "12.34", "true", "1e5"])
def test_from_env_rejects_invalid_integers(var_name: str, bad_int: str) -> None:
    env = {**_minimal_env(), var_name: bad_int}
    with pytest.raises(ConfigError):
        ActionContext.from_env(env=env)
    with pytest.raises(ConfigError):
        AsyncActionContext.from_env(env=env)


def test_from_env_rejects_invalid_trusted_bool() -> None:
    env = {**_minimal_env(), "ENACTR_TRUSTED": "maybe"}
    with pytest.raises(ConfigError):
        ActionContext.from_env(env=env)
    with pytest.raises(ConfigError):
        AsyncActionContext.from_env(env=env)


# ---------------------------------------------------------------------------
# 3. URL/TLS Enforcement & Credential Redaction
# ---------------------------------------------------------------------------


async def test_action_context_url_validation_and_redaction() -> None:
    # Non-loopback http:// rejected unless allow_insecure_http=True
    with pytest.raises(ConfigError):
        ActionContext.from_env(env=_minimal_env("http://api.enactr.io"))
    with pytest.raises(ConfigError):
        AsyncActionContext.from_env(env=_minimal_env("http://api.enactr.io"))

    with ActionContext.from_env(env=_minimal_env("http://api.enactr.io"), allow_insecure_http=True) as ctx:
        assert ctx._server_url == "http://api.enactr.io"
    async with AsyncActionContext.from_env(
        env=_minimal_env("http://api.enactr.io"), allow_insecure_http=True
    ) as actx:
        assert actx._server_url == "http://api.enactr.io"

    # Loopback http:// allowed
    for loopback in ("http://127.0.0.1:8080", "http://localhost:8080", "http://[::1]:8080"):
        with ActionContext.from_env(env=_minimal_env(loopback)) as ctx:
            assert ctx._server_url == loopback
        async with AsyncActionContext.from_env(env=_minimal_env(loopback)) as actx:
            assert actx._server_url == loopback

    # Redaction: repr/str never leak ENACTR_ACTION_TOKEN
    with ActionContext.from_env(env=_full_18_env()) as ctx:
        for rendered in (repr(ctx), str(ctx), repr(ctx._auth), str(ctx._auth), repr(ctx._transport)):
            assert ACTION_TOKEN not in rendered
            assert "pod_action_jwt_secret_payload" not in rendered

    async with AsyncActionContext.from_env(env=_full_18_env()) as actx:
        for rendered in (repr(actx), str(actx), repr(actx._auth), str(actx._auth), repr(actx._transport)):
            assert ACTION_TOKEN not in rendered
            assert "pod_action_jwt_secret_payload" not in rendered


# ---------------------------------------------------------------------------
# 4. Local Validation on set_flow_metadata, get_flow_metadata, upload_actions
# ---------------------------------------------------------------------------


async def test_action_context_local_validation_sync_and_async() -> None:
    secret_meta = "SENSITIVE_META_VAL_DO_NOT_LEAK"
    bad_keys = ["", ".dot", "-dash", "bad key", "a/b", "k" * 256]

    with ActionContext.from_env(env=_full_18_env()) as ctx:
        for bad_key in bad_keys:
            with pytest.raises(InvalidArgumentError):
                ctx.set_flow_metadata(bad_key, "ok")
            with pytest.raises(InvalidArgumentError):
                ctx.get_flow_metadata(bad_key)

        with pytest.raises(InvalidArgumentError) as exc_big:
            ctx.set_flow_metadata("release.digest", secret_meta + ("x" * MAX_METADATA_VALUE_BYTES))
        assert secret_meta not in str(exc_big.value)
        assert secret_meta not in repr(exc_big.value)

        with pytest.raises(InvalidArgumentError) as exc_nul:
            ctx.set_flow_metadata("release.digest", f"{secret_meta}\x00tail")
        assert secret_meta not in str(exc_nul.value)

        for bad_actions in (
            [],
            "",
            "   \n  ",
            [CommandAction(key="dup", command="a"), CommandAction(key="dup", command="b")],
            [CommandAction(key="a", depends_on=["missing"], command="echo hi")],
            [CommandAction(key="a", depends_on=["a"], command="echo hi")],
            [CommandAction(key="bad key", command="echo hi")],
            [GroupAction(key="g1", group="G1", actions=[GroupAction(key="g2", group="G2", actions=[CommandAction(key="c", command="true")])])],
        ):
            with pytest.raises(FlowValidationError):
                ctx.upload_actions(bad_actions)

    async with AsyncActionContext.from_env(env=_full_18_env()) as actx:
        for bad_key in bad_keys:
            with pytest.raises(InvalidArgumentError):
                await actx.set_flow_metadata(bad_key, "ok")
            with pytest.raises(InvalidArgumentError):
                await actx.get_flow_metadata(bad_key)

        with pytest.raises(InvalidArgumentError) as exc_big:
            await actx.set_flow_metadata("release.digest", secret_meta + ("x" * MAX_METADATA_VALUE_BYTES))
        assert secret_meta not in str(exc_big.value)

        with pytest.raises(InvalidArgumentError):
            await actx.set_flow_metadata("release.digest", "abc\x00def")

        for bad_actions in (
            [],
            "",
            "   ",
            [CommandAction(key="dup", command="a"), CommandAction(key="dup", command="b")],
            [CommandAction(key="a", depends_on=["missing"], command="echo hi")],
            [CommandAction(key="a", depends_on=["b"], command="a"), CommandAction(key="b", depends_on=["a"], command="b")],
        ):
            with pytest.raises(FlowValidationError):
                await actx.upload_actions(bad_actions)
