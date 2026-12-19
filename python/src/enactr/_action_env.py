"""In-pod ENACTR_* environment variable parsing and typed property mixin."""

from __future__ import annotations

import json
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

from enactr.errors import ConfigError


def _opt_str(env: Mapping[str, str], key: str) -> str | None:
    raw = env.get(key, "")
    return raw if raw != "" else None


def _opt_int(env: Mapping[str, str], *keys: str) -> int | None:
    for key in keys:
        raw = env.get(key, "").strip()
        if raw:
            try:
                return int(raw)
            except ValueError as exc:
                raise ConfigError(f"{key} must be an integer, got {raw!r}") from exc
    return None


def _int_or_zero(env: Mapping[str, str], key: str) -> int:
    val = _opt_int(env, key)
    return 0 if val is None else val


def _parse_bool(env: Mapping[str, str], key: str) -> bool:
    raw = env.get(key, "").strip().lower()
    if raw in {"", "false", "0", "no"}:
        return False
    if raw in {"true", "1", "yes"}:
        return True
    raise ConfigError(f"{key} must be a boolean, got {env.get(key)!r}")


def _json_value_to_str(value: Any) -> str:
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    return str(value)


def _parse_json_str_map(env: Mapping[str, str], key: str) -> dict[str, str]:
    raw = env.get(key, "").strip()
    if not raw:
        return {}
    try:
        parsed = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise ConfigError(f"{key} contains malformed JSON: {exc.msg}") from exc
    if not isinstance(parsed, dict):
        raise ConfigError(f"{key} must be a JSON object")
    return {str(k): _json_value_to_str(v) for k, v in parsed.items()}


@dataclass(frozen=True)
class ActionEnv:
    """Immutable typed view of the ENACTR_* environment injected into an action pod."""

    run_id: str
    run_number: int
    run_attempt: int
    run_message: str
    run_url: str
    action_id: str
    action_key: str
    label: str
    flow_id: str
    flow: str
    flow_ref: str
    flow_sha: str
    workspace: str
    ref: str
    ref_name: str
    ref_type: str
    sha: str
    tag: str
    event_name: str
    event_action: str
    event_path: Path | None
    pull_request: int | None
    base_ref: str | None
    head_ref: str | None
    head_sha: str | None
    repository: str
    repository_owner: str
    repository_id: str
    repository_url: str
    repository_ssh_url: str
    actor: str
    triggering_actor: str
    parallel_job: int | None
    parallel_job_count: int | None
    agent_id: str
    agent_name: str
    trusted: bool
    cache_dir: str
    inputs: dict[str, str] = field(default_factory=dict)
    unblock_inputs: dict[str, str] = field(default_factory=dict)

    @classmethod
    def from_mapping(cls, env: Mapping[str, str]) -> ActionEnv:
        raw_event_path = env.get("ENACTR_EVENT_PATH", "").strip()
        return cls(
            run_id=env.get("ENACTR_RUN_ID", ""),
            run_number=_int_or_zero(env, "ENACTR_RUN_NUMBER"),
            run_attempt=_int_or_zero(env, "ENACTR_RUN_ATTEMPT"),
            run_message=env.get("ENACTR_RUN_MESSAGE", ""),
            run_url=env.get("ENACTR_RUN_URL", ""),
            action_id=env.get("ENACTR_ACTION_ID", ""),
            action_key=env.get("ENACTR_ACTION_KEY", ""),
            label=env.get("ENACTR_LABEL", ""),
            flow_id=env.get("ENACTR_FLOW_ID", ""),
            flow=env.get("ENACTR_FLOW", ""),
            flow_ref=env.get("ENACTR_FLOW_REF", ""),
            flow_sha=env.get("ENACTR_FLOW_SHA", ""),
            workspace=env.get("ENACTR_WORKSPACE", ""),
            ref=env.get("ENACTR_REF", ""),
            ref_name=env.get("ENACTR_REF_NAME") or env.get("ENACTR_BRANCH", ""),
            ref_type=env.get("ENACTR_REF_TYPE", ""),
            sha=env.get("ENACTR_SHA") or env.get("ENACTR_COMMIT", ""),
            tag=env.get("ENACTR_TAG", ""),
            event_name=env.get("ENACTR_EVENT_NAME", ""),
            event_action=env.get("ENACTR_EVENT_ACTION", ""),
            event_path=Path(raw_event_path) if raw_event_path else None,
            pull_request=_opt_int(env, "ENACTR_PULL_REQUEST", "ENACTR_PR_NUMBER"),
            base_ref=_opt_str(env, "ENACTR_BASE_REF"),
            head_ref=_opt_str(env, "ENACTR_HEAD_REF"),
            head_sha=_opt_str(env, "ENACTR_HEAD_SHA"),
            repository=env.get("ENACTR_REPOSITORY", ""),
            repository_owner=env.get("ENACTR_REPOSITORY_OWNER", ""),
            repository_id=env.get("ENACTR_REPOSITORY_ID", ""),
            repository_url=env.get("ENACTR_REPOSITORY_URL", ""),
            repository_ssh_url=env.get("ENACTR_REPOSITORY_SSH_URL", ""),
            actor=env.get("ENACTR_ACTOR", ""),
            triggering_actor=env.get("ENACTR_TRIGGERING_ACTOR", ""),
            parallel_job=_opt_int(env, "ENACTR_PARALLEL_JOB"),
            parallel_job_count=_opt_int(env, "ENACTR_PARALLEL_JOB_COUNT"),
            agent_id=env.get("ENACTR_AGENT_ID", ""),
            agent_name=env.get("ENACTR_AGENT_NAME", ""),
            trusted=_parse_bool(env, "ENACTR_TRUSTED"),
            cache_dir=env.get("ENACTR_CACHE_DIR", ""),
            inputs=_parse_json_str_map(env, "ENACTR_INPUTS"),
            unblock_inputs=_parse_json_str_map(env, "ENACTR_UNBLOCK_INPUTS"),
        )


class ActionEnvMixin:
    """Shared typed ENACTR_* properties and read_event() for ActionContext and AsyncActionContext."""

    _env: ActionEnv

    @property
    def run_id(self) -> str:
        return self._env.run_id

    @property
    def run_number(self) -> int:
        return self._env.run_number

    @property
    def run_attempt(self) -> int:
        return self._env.run_attempt

    @property
    def run_message(self) -> str:
        return self._env.run_message

    @property
    def run_url(self) -> str:
        return self._env.run_url

    @property
    def action_id(self) -> str:
        return self._env.action_id

    @property
    def action_key(self) -> str:
        return self._env.action_key

    @property
    def label(self) -> str:
        return self._env.label

    @property
    def flow_id(self) -> str:
        return self._env.flow_id

    @property
    def flow(self) -> str:
        return self._env.flow

    @property
    def flow_ref(self) -> str:
        return self._env.flow_ref

    @property
    def flow_sha(self) -> str:
        return self._env.flow_sha

    @property
    def workspace(self) -> str:
        return self._env.workspace

    @property
    def ref(self) -> str:
        return self._env.ref

    @property
    def ref_name(self) -> str:
        return self._env.ref_name

    @property
    def branch(self) -> str:
        return self._env.ref_name

    @property
    def ref_type(self) -> str:
        return self._env.ref_type

    @property
    def sha(self) -> str:
        return self._env.sha

    @property
    def commit(self) -> str:
        return self._env.sha

    @property
    def tag(self) -> str:
        return self._env.tag

    @property
    def event_name(self) -> str:
        return self._env.event_name

    @property
    def event_action(self) -> str:
        return self._env.event_action

    @property
    def event_path(self) -> Path | None:
        return self._env.event_path

    @property
    def pull_request(self) -> int | None:
        return self._env.pull_request

    @property
    def pr_number(self) -> int | None:
        return self._env.pull_request

    @property
    def base_ref(self) -> str | None:
        return self._env.base_ref

    @property
    def head_ref(self) -> str | None:
        return self._env.head_ref

    @property
    def head_sha(self) -> str | None:
        return self._env.head_sha

    @property
    def repository(self) -> str:
        return self._env.repository

    @property
    def repository_owner(self) -> str:
        return self._env.repository_owner

    @property
    def repository_id(self) -> str:
        return self._env.repository_id

    @property
    def repository_url(self) -> str:
        return self._env.repository_url

    @property
    def repository_ssh_url(self) -> str:
        return self._env.repository_ssh_url

    @property
    def actor(self) -> str:
        return self._env.actor

    @property
    def triggering_actor(self) -> str:
        return self._env.triggering_actor

    @property
    def parallel_job(self) -> int | None:
        return self._env.parallel_job

    @property
    def parallel_job_count(self) -> int | None:
        return self._env.parallel_job_count

    @property
    def agent_id(self) -> str:
        return self._env.agent_id

    @property
    def agent_name(self) -> str:
        return self._env.agent_name

    @property
    def trusted(self) -> bool:
        return self._env.trusted

    @property
    def cache_dir(self) -> str:
        return self._env.cache_dir

    @property
    def inputs(self) -> dict[str, str]:
        return dict(self._env.inputs)

    @property
    def unblock_inputs(self) -> dict[str, str]:
        return dict(self._env.unblock_inputs)

    def read_event(self) -> dict[str, Any] | None:
        """Read and parse ENACTR_EVENT_PATH JSON if set and present."""
        if self._env.event_path is None:
            return None
        try:
            raw = self._env.event_path.read_text(encoding="utf-8")
        except FileNotFoundError:
            return None
        try:
            data = json.loads(raw)
        except json.JSONDecodeError as exc:
            raise ConfigError(f"ENACTR_EVENT_PATH contains malformed JSON: {exc.msg}") from exc
        if not isinstance(data, dict):
            raise ConfigError("ENACTR_EVENT_PATH did not contain a JSON object")
        return data
