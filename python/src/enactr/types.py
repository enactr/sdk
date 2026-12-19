"""Domain models and client-side RPC payload bound validators."""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from datetime import datetime, timedelta
from enum import IntEnum

from enactr.errors import InvalidArgumentError

_METADATA_KEY_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,254}$")
MAX_METADATA_VALUE_BYTES = 32 * 1024
MAX_SECRET_OR_VARIABLE_BYTES = 64 * 1024


def validate_metadata_key(key: str) -> None:
    if not isinstance(key, str) or not _METADATA_KEY_RE.fullmatch(key):
        raise InvalidArgumentError(
            f"Invalid metadata key {key!r}: must be 1..=255 chars matching ^[A-Za-z0-9][A-Za-z0-9._-]*$"
        )


def validate_metadata_value(value: str) -> None:
    if "\x00" in value:
        raise InvalidArgumentError("Metadata value must not contain NUL bytes")
    try:
        encoded = value.encode("utf-8")
    except UnicodeEncodeError as exc:
        raise InvalidArgumentError("Metadata value must be valid UTF-8") from exc
    if len(encoded) > MAX_METADATA_VALUE_BYTES:
        raise InvalidArgumentError(f"Metadata value exceeds {MAX_METADATA_VALUE_BYTES} bytes")


def validate_secret_payload(name: str, value: str | bytes) -> bytes:
    if not name or not name.strip():
        raise InvalidArgumentError("Secret name must not be empty")
    if isinstance(value, str):
        try:
            raw = value.encode("utf-8")
        except UnicodeEncodeError as exc:
            raise InvalidArgumentError("Secret value must be valid UTF-8") from exc
    elif isinstance(value, (bytes, bytearray)):
        raw = bytes(value)
        try:
            raw.decode("utf-8")
        except UnicodeDecodeError as exc:
            raise InvalidArgumentError("Secret value must be valid UTF-8") from exc
    else:
        raise InvalidArgumentError("Secret value must be str or bytes")

    if not raw:
        raise InvalidArgumentError("Secret value must not be empty")
    if len(raw) > MAX_SECRET_OR_VARIABLE_BYTES:
        raise InvalidArgumentError(f"Secret value exceeds {MAX_SECRET_OR_VARIABLE_BYTES} bytes")
    return raw


def validate_variable_payload(name: str, value: str) -> None:
    if not name or not name.strip():
        raise InvalidArgumentError("Variable name must not be empty")
    try:
        encoded = value.encode("utf-8")
    except UnicodeEncodeError as exc:
        raise InvalidArgumentError("Variable value must be valid UTF-8") from exc
    if len(encoded) > MAX_SECRET_OR_VARIABLE_BYTES:
        raise InvalidArgumentError(f"Variable value exceeds {MAX_SECRET_OR_VARIABLE_BYTES} bytes")


def validate_flow_ref(flow_ref: str) -> None:
    if not isinstance(flow_ref, str) or not flow_ref.strip():
        raise InvalidArgumentError("flow_ref must not be empty")


def validate_run_number(run_number: int) -> None:
    if isinstance(run_number, bool) or not isinstance(run_number, int) or run_number < 1:
        raise InvalidArgumentError(f"run_number must be a positive integer, got {run_number!r}")


class FlowHealth(IntEnum):
    UNSPECIFIED = 0
    RUNNING = 1
    PASSING = 2
    FAILING = 3
    BLOCKED = 4


class FlowSort(IntEnum):
    UNSPECIFIED = 0
    NAME = 1
    LAST_RUN = 2


class ActionGraphEntryKind(IntEnum):
    UNSPECIFIED = 0
    ACTION = 1
    GROUP = 2
    FANOUT = 3
    EXPLICIT_WAIT = 4
    IMPLICIT_CONVERGENCE = 5


class ActionGraphFanoutKind(IntEnum):
    UNSPECIFIED = 0
    PARALLEL = 1
    MATRIX = 2


@dataclass(frozen=True)
class Resources:
    cpu: str = ""
    memory: str = ""


@dataclass(frozen=True)
class FlowInfo:
    id: str
    workspace_id: str
    flow_ref: str
    source: str
    owner: str
    repo: str
    path: str
    file: str
    display_name: str
    state: str
    on_default_branch: bool
    concurrency: int
    health: FlowHealth
    last_run_number: int
    last_run_at: datetime | None
    scheduled: bool
    next_scheduled_at: datetime | None
    created_at: datetime | None
    updated_at: datetime | None


@dataclass(frozen=True)
class FlowPage:
    flows: list[FlowInfo]
    next_page_token: str
    total_count: int


@dataclass(frozen=True)
class PutFlowResult:
    flow: FlowInfo
    sha: str


@dataclass(frozen=True)
class FlowSource:
    content: str
    sha: str


@dataclass(frozen=True)
class DispatchInput:
    name: str
    type: str
    description: str
    required: bool
    default: str
    options: list[str] = field(default_factory=list)


@dataclass(frozen=True)
class DispatchInputs:
    ref: str
    ref_type: str
    sha: str
    inputs: list[DispatchInput] = field(default_factory=list)


@dataclass(frozen=True)
class Run:
    id: str
    flow_id: str
    number: int
    attempt: int
    state: str
    is_terminal: bool
    event_name: str
    event_action: str
    ref: str
    ref_name: str
    ref_type: str
    sha: str
    message: str
    definition_sha: str
    definition_blob_sha: str
    head_ref: str
    base_ref: str
    head_sha: str
    pull_request_number: int
    head_repository: str
    actor: str
    triggering_actor: str
    trusted: bool
    inputs: dict[str, str]
    trigger_id: str
    triggered_at: datetime | None
    env: dict[str, str]
    meta_data: dict[str, str]
    created_at: datetime | None
    started_at: datetime | None
    finished_at: datetime | None
    actor_user_id: str
    triggering_actor_user_id: str


@dataclass(frozen=True)
class RunAction:
    id: str
    run_id: str
    key: str
    label: str
    action_type: str
    state: str
    command: str
    image: str
    agent_query: dict[str, str]
    env: dict[str, str]
    depends_on: list[str]
    parent_group_id: str
    sort_order: int
    exit_code: int
    agent_id: str
    retry_count: int
    max_retries: int
    parallelism: int
    parallel_index: int
    priority: int
    created_at: datetime | None
    started_at: datetime | None
    finished_at: datetime | None
    is_terminal: bool
    generated_by_action_id: str
    timeout: timedelta | None
    environment_variables: dict[str, str]
    prompt: str
    input_fields: list[DispatchInput]
    matrix_values: dict[str, str]
    error_type: str
    error_reason: str
    resources: Resources | None


@dataclass(frozen=True)
class ActionGraphEntry:
    kind: ActionGraphEntryKind
    level: int
    action: RunAction | None
    fanout_kind: ActionGraphFanoutKind
    aggregate_state: str
    aggregate_started_at: datetime | None
    aggregate_finished_at: datetime | None
    count: int
    label: str


@dataclass(frozen=True)
class ActionGraph:
    entries: list[ActionGraphEntry] = field(default_factory=list)


@dataclass(frozen=True)
class Annotation:
    id: str
    run_id: str
    action_id: str
    style: str
    body: str
    created_at: datetime | None


@dataclass(frozen=True)
class RunSnapshot:
    run: Run
    graph: ActionGraph
    commit_url: str
    head_commit_url: str
    pull_request_url: str
    superseded_action_ids: dict[str, str]
    annotations: list[Annotation]


@dataclass(frozen=True)
class RunPage:
    runs: list[Run]
    next_page_token: str


@dataclass(frozen=True)
class Metadata:
    flow_id: str
    scope: str
    key: str
    value: str
    run_id: str
    action_id: str
    created_at: datetime | None
    updated_at: datetime | None


@dataclass(frozen=True)
class WorkspaceSecret:
    id: str
    name: str
    workspace_id: str
    created_by: str
    created_at: datetime | None
    updated_at: datetime | None


@dataclass(frozen=True)
class WorkspaceSecretEvent:
    id: int
    event_type: str
    secret_names: list[str]
    actor_id: str
    action_id: str
    run_id: str
    created_at: datetime | None
    actor_display: str
    flow_name: str
    run_number: int
    action_label: str


@dataclass(frozen=True)
class WorkspaceVariable:
    id: str
    name: str
    value: str
    workspace_id: str
    created_by: str
    created_at: datetime | None
    updated_at: datetime | None


@dataclass(frozen=True)
class UploadActionsResult:
    actions_created: int
    inserted_actions: list[RunAction]
