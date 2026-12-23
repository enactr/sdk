from enactr.proto.enactr.v1 import common_pb2 as _common_pb2
from google.protobuf import duration_pb2 as _duration_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from typing import ClassVar as _ClassVar, Iterable as _Iterable, Mapping as _Mapping, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class ActionGraphEntryKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ACTION_GRAPH_ENTRY_KIND_UNSPECIFIED: _ClassVar[ActionGraphEntryKind]
    ACTION_GRAPH_ENTRY_KIND_ACTION: _ClassVar[ActionGraphEntryKind]
    ACTION_GRAPH_ENTRY_KIND_GROUP: _ClassVar[ActionGraphEntryKind]
    ACTION_GRAPH_ENTRY_KIND_FANOUT: _ClassVar[ActionGraphEntryKind]
    ACTION_GRAPH_ENTRY_KIND_EXPLICIT_WAIT: _ClassVar[ActionGraphEntryKind]
    ACTION_GRAPH_ENTRY_KIND_IMPLICIT_CONVERGENCE: _ClassVar[ActionGraphEntryKind]

class ActionGraphFanoutKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ACTION_GRAPH_FANOUT_KIND_UNSPECIFIED: _ClassVar[ActionGraphFanoutKind]
    ACTION_GRAPH_FANOUT_KIND_PARALLEL: _ClassVar[ActionGraphFanoutKind]
    ACTION_GRAPH_FANOUT_KIND_MATRIX: _ClassVar[ActionGraphFanoutKind]
ACTION_GRAPH_ENTRY_KIND_UNSPECIFIED: ActionGraphEntryKind
ACTION_GRAPH_ENTRY_KIND_ACTION: ActionGraphEntryKind
ACTION_GRAPH_ENTRY_KIND_GROUP: ActionGraphEntryKind
ACTION_GRAPH_ENTRY_KIND_FANOUT: ActionGraphEntryKind
ACTION_GRAPH_ENTRY_KIND_EXPLICIT_WAIT: ActionGraphEntryKind
ACTION_GRAPH_ENTRY_KIND_IMPLICIT_CONVERGENCE: ActionGraphEntryKind
ACTION_GRAPH_FANOUT_KIND_UNSPECIFIED: ActionGraphFanoutKind
ACTION_GRAPH_FANOUT_KIND_PARALLEL: ActionGraphFanoutKind
ACTION_GRAPH_FANOUT_KIND_MATRIX: ActionGraphFanoutKind

class Run(_message.Message):
    __slots__ = ("id", "flow_id", "number", "attempt", "state", "is_terminal", "event_name", "event_action", "ref", "ref_name", "ref_type", "sha", "message", "definition_sha", "definition_blob_sha", "head_ref", "base_ref", "head_sha", "pull_request_number", "head_repository", "actor", "triggering_actor", "trusted", "inputs", "trigger_id", "triggered_at", "env", "meta_data", "created_at", "started_at", "finished_at", "actor_user_id", "triggering_actor_user_id")
    class InputsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    class EnvEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    class MetaDataEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    ID_FIELD_NUMBER: _ClassVar[int]
    FLOW_ID_FIELD_NUMBER: _ClassVar[int]
    NUMBER_FIELD_NUMBER: _ClassVar[int]
    ATTEMPT_FIELD_NUMBER: _ClassVar[int]
    STATE_FIELD_NUMBER: _ClassVar[int]
    IS_TERMINAL_FIELD_NUMBER: _ClassVar[int]
    EVENT_NAME_FIELD_NUMBER: _ClassVar[int]
    EVENT_ACTION_FIELD_NUMBER: _ClassVar[int]
    REF_FIELD_NUMBER: _ClassVar[int]
    REF_NAME_FIELD_NUMBER: _ClassVar[int]
    REF_TYPE_FIELD_NUMBER: _ClassVar[int]
    SHA_FIELD_NUMBER: _ClassVar[int]
    MESSAGE_FIELD_NUMBER: _ClassVar[int]
    DEFINITION_SHA_FIELD_NUMBER: _ClassVar[int]
    DEFINITION_BLOB_SHA_FIELD_NUMBER: _ClassVar[int]
    HEAD_REF_FIELD_NUMBER: _ClassVar[int]
    BASE_REF_FIELD_NUMBER: _ClassVar[int]
    HEAD_SHA_FIELD_NUMBER: _ClassVar[int]
    PULL_REQUEST_NUMBER_FIELD_NUMBER: _ClassVar[int]
    HEAD_REPOSITORY_FIELD_NUMBER: _ClassVar[int]
    ACTOR_FIELD_NUMBER: _ClassVar[int]
    TRIGGERING_ACTOR_FIELD_NUMBER: _ClassVar[int]
    TRUSTED_FIELD_NUMBER: _ClassVar[int]
    INPUTS_FIELD_NUMBER: _ClassVar[int]
    TRIGGER_ID_FIELD_NUMBER: _ClassVar[int]
    TRIGGERED_AT_FIELD_NUMBER: _ClassVar[int]
    ENV_FIELD_NUMBER: _ClassVar[int]
    META_DATA_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    STARTED_AT_FIELD_NUMBER: _ClassVar[int]
    FINISHED_AT_FIELD_NUMBER: _ClassVar[int]
    ACTOR_USER_ID_FIELD_NUMBER: _ClassVar[int]
    TRIGGERING_ACTOR_USER_ID_FIELD_NUMBER: _ClassVar[int]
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
    inputs: _containers.ScalarMap[str, str]
    trigger_id: str
    triggered_at: _timestamp_pb2.Timestamp
    env: _containers.ScalarMap[str, str]
    meta_data: _containers.ScalarMap[str, str]
    created_at: _timestamp_pb2.Timestamp
    started_at: _timestamp_pb2.Timestamp
    finished_at: _timestamp_pb2.Timestamp
    actor_user_id: str
    triggering_actor_user_id: str
    def __init__(self, id: _Optional[str] = ..., flow_id: _Optional[str] = ..., number: _Optional[int] = ..., attempt: _Optional[int] = ..., state: _Optional[str] = ..., is_terminal: bool = ..., event_name: _Optional[str] = ..., event_action: _Optional[str] = ..., ref: _Optional[str] = ..., ref_name: _Optional[str] = ..., ref_type: _Optional[str] = ..., sha: _Optional[str] = ..., message: _Optional[str] = ..., definition_sha: _Optional[str] = ..., definition_blob_sha: _Optional[str] = ..., head_ref: _Optional[str] = ..., base_ref: _Optional[str] = ..., head_sha: _Optional[str] = ..., pull_request_number: _Optional[int] = ..., head_repository: _Optional[str] = ..., actor: _Optional[str] = ..., triggering_actor: _Optional[str] = ..., trusted: bool = ..., inputs: _Optional[_Mapping[str, str]] = ..., trigger_id: _Optional[str] = ..., triggered_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., env: _Optional[_Mapping[str, str]] = ..., meta_data: _Optional[_Mapping[str, str]] = ..., created_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., started_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., finished_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., actor_user_id: _Optional[str] = ..., triggering_actor_user_id: _Optional[str] = ...) -> None: ...

class Action(_message.Message):
    __slots__ = ("id", "run_id", "key", "label", "action_type", "state", "command", "image", "agent_query", "env", "depends_on", "parent_group_id", "sort_order", "exit_code", "agent_id", "retry_count", "max_retries", "parallelism", "parallel_index", "priority", "created_at", "started_at", "finished_at", "is_terminal", "generated_by_action_id", "timeout", "environment_variables", "prompt", "input_fields", "matrix_values", "error_type", "error_reason", "resources")
    class AgentQueryEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    class EnvEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    class EnvironmentVariablesEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    class MatrixValuesEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    KEY_FIELD_NUMBER: _ClassVar[int]
    LABEL_FIELD_NUMBER: _ClassVar[int]
    ACTION_TYPE_FIELD_NUMBER: _ClassVar[int]
    STATE_FIELD_NUMBER: _ClassVar[int]
    COMMAND_FIELD_NUMBER: _ClassVar[int]
    IMAGE_FIELD_NUMBER: _ClassVar[int]
    AGENT_QUERY_FIELD_NUMBER: _ClassVar[int]
    ENV_FIELD_NUMBER: _ClassVar[int]
    DEPENDS_ON_FIELD_NUMBER: _ClassVar[int]
    PARENT_GROUP_ID_FIELD_NUMBER: _ClassVar[int]
    SORT_ORDER_FIELD_NUMBER: _ClassVar[int]
    EXIT_CODE_FIELD_NUMBER: _ClassVar[int]
    AGENT_ID_FIELD_NUMBER: _ClassVar[int]
    RETRY_COUNT_FIELD_NUMBER: _ClassVar[int]
    MAX_RETRIES_FIELD_NUMBER: _ClassVar[int]
    PARALLELISM_FIELD_NUMBER: _ClassVar[int]
    PARALLEL_INDEX_FIELD_NUMBER: _ClassVar[int]
    PRIORITY_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    STARTED_AT_FIELD_NUMBER: _ClassVar[int]
    FINISHED_AT_FIELD_NUMBER: _ClassVar[int]
    IS_TERMINAL_FIELD_NUMBER: _ClassVar[int]
    GENERATED_BY_ACTION_ID_FIELD_NUMBER: _ClassVar[int]
    TIMEOUT_FIELD_NUMBER: _ClassVar[int]
    ENVIRONMENT_VARIABLES_FIELD_NUMBER: _ClassVar[int]
    PROMPT_FIELD_NUMBER: _ClassVar[int]
    INPUT_FIELDS_FIELD_NUMBER: _ClassVar[int]
    MATRIX_VALUES_FIELD_NUMBER: _ClassVar[int]
    ERROR_TYPE_FIELD_NUMBER: _ClassVar[int]
    ERROR_REASON_FIELD_NUMBER: _ClassVar[int]
    RESOURCES_FIELD_NUMBER: _ClassVar[int]
    id: str
    run_id: str
    key: str
    label: str
    action_type: str
    state: str
    command: str
    image: str
    agent_query: _containers.ScalarMap[str, str]
    env: _containers.ScalarMap[str, str]
    depends_on: _containers.RepeatedScalarFieldContainer[str]
    parent_group_id: str
    sort_order: int
    exit_code: int
    agent_id: str
    retry_count: int
    max_retries: int
    parallelism: int
    parallel_index: int
    priority: int
    created_at: _timestamp_pb2.Timestamp
    started_at: _timestamp_pb2.Timestamp
    finished_at: _timestamp_pb2.Timestamp
    is_terminal: bool
    generated_by_action_id: str
    timeout: _duration_pb2.Duration
    environment_variables: _containers.ScalarMap[str, str]
    prompt: str
    input_fields: _containers.RepeatedCompositeFieldContainer[DispatchInput]
    matrix_values: _containers.ScalarMap[str, str]
    error_type: str
    error_reason: str
    resources: _common_pb2.Resources
    def __init__(self, id: _Optional[str] = ..., run_id: _Optional[str] = ..., key: _Optional[str] = ..., label: _Optional[str] = ..., action_type: _Optional[str] = ..., state: _Optional[str] = ..., command: _Optional[str] = ..., image: _Optional[str] = ..., agent_query: _Optional[_Mapping[str, str]] = ..., env: _Optional[_Mapping[str, str]] = ..., depends_on: _Optional[_Iterable[str]] = ..., parent_group_id: _Optional[str] = ..., sort_order: _Optional[int] = ..., exit_code: _Optional[int] = ..., agent_id: _Optional[str] = ..., retry_count: _Optional[int] = ..., max_retries: _Optional[int] = ..., parallelism: _Optional[int] = ..., parallel_index: _Optional[int] = ..., priority: _Optional[int] = ..., created_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., started_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., finished_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., is_terminal: bool = ..., generated_by_action_id: _Optional[str] = ..., timeout: _Optional[_Union[_duration_pb2.Duration, _Mapping]] = ..., environment_variables: _Optional[_Mapping[str, str]] = ..., prompt: _Optional[str] = ..., input_fields: _Optional[_Iterable[_Union[DispatchInput, _Mapping]]] = ..., matrix_values: _Optional[_Mapping[str, str]] = ..., error_type: _Optional[str] = ..., error_reason: _Optional[str] = ..., resources: _Optional[_Union[_common_pb2.Resources, _Mapping]] = ...) -> None: ...

class ActionGraphEntry(_message.Message):
    __slots__ = ("kind", "level", "action", "fanout_kind", "aggregate_state", "aggregate_started_at", "aggregate_finished_at", "count", "label")
    KIND_FIELD_NUMBER: _ClassVar[int]
    LEVEL_FIELD_NUMBER: _ClassVar[int]
    ACTION_FIELD_NUMBER: _ClassVar[int]
    FANOUT_KIND_FIELD_NUMBER: _ClassVar[int]
    AGGREGATE_STATE_FIELD_NUMBER: _ClassVar[int]
    AGGREGATE_STARTED_AT_FIELD_NUMBER: _ClassVar[int]
    AGGREGATE_FINISHED_AT_FIELD_NUMBER: _ClassVar[int]
    COUNT_FIELD_NUMBER: _ClassVar[int]
    LABEL_FIELD_NUMBER: _ClassVar[int]
    kind: ActionGraphEntryKind
    level: int
    action: Action
    fanout_kind: ActionGraphFanoutKind
    aggregate_state: str
    aggregate_started_at: _timestamp_pb2.Timestamp
    aggregate_finished_at: _timestamp_pb2.Timestamp
    count: int
    label: str
    def __init__(self, kind: _Optional[_Union[ActionGraphEntryKind, str]] = ..., level: _Optional[int] = ..., action: _Optional[_Union[Action, _Mapping]] = ..., fanout_kind: _Optional[_Union[ActionGraphFanoutKind, str]] = ..., aggregate_state: _Optional[str] = ..., aggregate_started_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., aggregate_finished_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., count: _Optional[int] = ..., label: _Optional[str] = ...) -> None: ...

class ActionGraphEdge(_message.Message):
    __slots__ = ("from_action_id", "to_action_id", "allow_failure")
    FROM_ACTION_ID_FIELD_NUMBER: _ClassVar[int]
    TO_ACTION_ID_FIELD_NUMBER: _ClassVar[int]
    ALLOW_FAILURE_FIELD_NUMBER: _ClassVar[int]
    from_action_id: str
    to_action_id: str
    allow_failure: bool
    def __init__(self, from_action_id: _Optional[str] = ..., to_action_id: _Optional[str] = ..., allow_failure: bool = ...) -> None: ...

class ActionGraph(_message.Message):
    __slots__ = ("entries", "edges")
    ENTRIES_FIELD_NUMBER: _ClassVar[int]
    EDGES_FIELD_NUMBER: _ClassVar[int]
    entries: _containers.RepeatedCompositeFieldContainer[ActionGraphEntry]
    edges: _containers.RepeatedCompositeFieldContainer[ActionGraphEdge]
    def __init__(self, entries: _Optional[_Iterable[_Union[ActionGraphEntry, _Mapping]]] = ..., edges: _Optional[_Iterable[_Union[ActionGraphEdge, _Mapping]]] = ...) -> None: ...

class Annotation(_message.Message):
    __slots__ = ("id", "run_id", "action_id", "style", "body", "created_at")
    ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    ACTION_ID_FIELD_NUMBER: _ClassVar[int]
    STYLE_FIELD_NUMBER: _ClassVar[int]
    BODY_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    id: str
    run_id: str
    action_id: str
    style: str
    body: str
    created_at: _timestamp_pb2.Timestamp
    def __init__(self, id: _Optional[str] = ..., run_id: _Optional[str] = ..., action_id: _Optional[str] = ..., style: _Optional[str] = ..., body: _Optional[str] = ..., created_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class CreateRunRequest(_message.Message):
    __slots__ = ("flow_ref", "env", "meta_data", "ref", "inputs")
    class EnvEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    class MetaDataEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    class InputsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    ENV_FIELD_NUMBER: _ClassVar[int]
    META_DATA_FIELD_NUMBER: _ClassVar[int]
    REF_FIELD_NUMBER: _ClassVar[int]
    INPUTS_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    env: _containers.ScalarMap[str, str]
    meta_data: _containers.ScalarMap[str, str]
    ref: str
    inputs: _containers.ScalarMap[str, str]
    def __init__(self, flow_ref: _Optional[str] = ..., env: _Optional[_Mapping[str, str]] = ..., meta_data: _Optional[_Mapping[str, str]] = ..., ref: _Optional[str] = ..., inputs: _Optional[_Mapping[str, str]] = ...) -> None: ...

class CreateRunResponse(_message.Message):
    __slots__ = ("run",)
    RUN_FIELD_NUMBER: _ClassVar[int]
    run: Run
    def __init__(self, run: _Optional[_Union[Run, _Mapping]] = ...) -> None: ...

class GetDispatchInputsRequest(_message.Message):
    __slots__ = ("flow_ref", "ref")
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    REF_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    ref: str
    def __init__(self, flow_ref: _Optional[str] = ..., ref: _Optional[str] = ...) -> None: ...

class DispatchInput(_message.Message):
    __slots__ = ("name", "type", "description", "required", "default", "options")
    NAME_FIELD_NUMBER: _ClassVar[int]
    TYPE_FIELD_NUMBER: _ClassVar[int]
    DESCRIPTION_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_FIELD_NUMBER: _ClassVar[int]
    DEFAULT_FIELD_NUMBER: _ClassVar[int]
    OPTIONS_FIELD_NUMBER: _ClassVar[int]
    name: str
    type: str
    description: str
    required: bool
    default: str
    options: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, name: _Optional[str] = ..., type: _Optional[str] = ..., description: _Optional[str] = ..., required: bool = ..., default: _Optional[str] = ..., options: _Optional[_Iterable[str]] = ...) -> None: ...

class GetDispatchInputsResponse(_message.Message):
    __slots__ = ("ref", "ref_type", "sha", "inputs")
    REF_FIELD_NUMBER: _ClassVar[int]
    REF_TYPE_FIELD_NUMBER: _ClassVar[int]
    SHA_FIELD_NUMBER: _ClassVar[int]
    INPUTS_FIELD_NUMBER: _ClassVar[int]
    ref: str
    ref_type: str
    sha: str
    inputs: _containers.RepeatedCompositeFieldContainer[DispatchInput]
    def __init__(self, ref: _Optional[str] = ..., ref_type: _Optional[str] = ..., sha: _Optional[str] = ..., inputs: _Optional[_Iterable[_Union[DispatchInput, _Mapping]]] = ...) -> None: ...

class GetRunRequest(_message.Message):
    __slots__ = ("flow_ref", "run_number")
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    RUN_NUMBER_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    run_number: int
    def __init__(self, flow_ref: _Optional[str] = ..., run_number: _Optional[int] = ...) -> None: ...

class GetRunResponse(_message.Message):
    __slots__ = ("run", "graph", "commit_url", "head_commit_url", "pull_request_url", "superseded_action_ids", "annotations")
    class SupersededActionIdsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    RUN_FIELD_NUMBER: _ClassVar[int]
    GRAPH_FIELD_NUMBER: _ClassVar[int]
    COMMIT_URL_FIELD_NUMBER: _ClassVar[int]
    HEAD_COMMIT_URL_FIELD_NUMBER: _ClassVar[int]
    PULL_REQUEST_URL_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDED_ACTION_IDS_FIELD_NUMBER: _ClassVar[int]
    ANNOTATIONS_FIELD_NUMBER: _ClassVar[int]
    run: Run
    graph: ActionGraph
    commit_url: str
    head_commit_url: str
    pull_request_url: str
    superseded_action_ids: _containers.ScalarMap[str, str]
    annotations: _containers.RepeatedCompositeFieldContainer[Annotation]
    def __init__(self, run: _Optional[_Union[Run, _Mapping]] = ..., graph: _Optional[_Union[ActionGraph, _Mapping]] = ..., commit_url: _Optional[str] = ..., head_commit_url: _Optional[str] = ..., pull_request_url: _Optional[str] = ..., superseded_action_ids: _Optional[_Mapping[str, str]] = ..., annotations: _Optional[_Iterable[_Union[Annotation, _Mapping]]] = ...) -> None: ...

class ListRunsRequest(_message.Message):
    __slots__ = ("flow_ref", "state", "page_size", "page_token")
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    STATE_FIELD_NUMBER: _ClassVar[int]
    PAGE_SIZE_FIELD_NUMBER: _ClassVar[int]
    PAGE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    state: str
    page_size: int
    page_token: str
    def __init__(self, flow_ref: _Optional[str] = ..., state: _Optional[str] = ..., page_size: _Optional[int] = ..., page_token: _Optional[str] = ...) -> None: ...

class ListRunsResponse(_message.Message):
    __slots__ = ("runs", "next_page_token")
    RUNS_FIELD_NUMBER: _ClassVar[int]
    NEXT_PAGE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    runs: _containers.RepeatedCompositeFieldContainer[Run]
    next_page_token: str
    def __init__(self, runs: _Optional[_Iterable[_Union[Run, _Mapping]]] = ..., next_page_token: _Optional[str] = ...) -> None: ...

class CancelRunRequest(_message.Message):
    __slots__ = ("flow_ref", "run_number")
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    RUN_NUMBER_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    run_number: int
    def __init__(self, flow_ref: _Optional[str] = ..., run_number: _Optional[int] = ...) -> None: ...

class CancelRunResponse(_message.Message):
    __slots__ = ("run",)
    RUN_FIELD_NUMBER: _ClassVar[int]
    run: Run
    def __init__(self, run: _Optional[_Union[Run, _Mapping]] = ...) -> None: ...

class RetryRunRequest(_message.Message):
    __slots__ = ("flow_ref", "run_number", "failed_only")
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    RUN_NUMBER_FIELD_NUMBER: _ClassVar[int]
    FAILED_ONLY_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    run_number: int
    failed_only: bool
    def __init__(self, flow_ref: _Optional[str] = ..., run_number: _Optional[int] = ..., failed_only: bool = ...) -> None: ...

class RetryRunResponse(_message.Message):
    __slots__ = ("run",)
    RUN_FIELD_NUMBER: _ClassVar[int]
    run: Run
    def __init__(self, run: _Optional[_Union[Run, _Mapping]] = ...) -> None: ...

class ApproveRunRequest(_message.Message):
    __slots__ = ("run_ref",)
    RUN_REF_FIELD_NUMBER: _ClassVar[int]
    run_ref: str
    def __init__(self, run_ref: _Optional[str] = ...) -> None: ...

class ApproveRunResponse(_message.Message):
    __slots__ = ("run",)
    RUN_FIELD_NUMBER: _ClassVar[int]
    run: Run
    def __init__(self, run: _Optional[_Union[Run, _Mapping]] = ...) -> None: ...

class UnblockActionRequest(_message.Message):
    __slots__ = ("action_id", "fields")
    class FieldsEntry(_message.Message):
        __slots__ = ("key", "value")
        KEY_FIELD_NUMBER: _ClassVar[int]
        VALUE_FIELD_NUMBER: _ClassVar[int]
        key: str
        value: str
        def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...
    ACTION_ID_FIELD_NUMBER: _ClassVar[int]
    FIELDS_FIELD_NUMBER: _ClassVar[int]
    action_id: str
    fields: _containers.ScalarMap[str, str]
    def __init__(self, action_id: _Optional[str] = ..., fields: _Optional[_Mapping[str, str]] = ...) -> None: ...

class UnblockActionResponse(_message.Message):
    __slots__ = ("action",)
    ACTION_FIELD_NUMBER: _ClassVar[int]
    action: Action
    def __init__(self, action: _Optional[_Union[Action, _Mapping]] = ...) -> None: ...

class SetMetaDataRequest(_message.Message):
    __slots__ = ("run_id", "key", "value")
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    KEY_FIELD_NUMBER: _ClassVar[int]
    VALUE_FIELD_NUMBER: _ClassVar[int]
    run_id: str
    key: str
    value: str
    def __init__(self, run_id: _Optional[str] = ..., key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...

class SetMetaDataResponse(_message.Message):
    __slots__ = ()
    def __init__(self) -> None: ...

class GetMetaDataRequest(_message.Message):
    __slots__ = ("run_id", "key")
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    KEY_FIELD_NUMBER: _ClassVar[int]
    run_id: str
    key: str
    def __init__(self, run_id: _Optional[str] = ..., key: _Optional[str] = ...) -> None: ...

class GetMetaDataResponse(_message.Message):
    __slots__ = ("value",)
    VALUE_FIELD_NUMBER: _ClassVar[int]
    value: str
    def __init__(self, value: _Optional[str] = ...) -> None: ...

class CreateAnnotationRequest(_message.Message):
    __slots__ = ("run_id", "action_id", "style", "body")
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    ACTION_ID_FIELD_NUMBER: _ClassVar[int]
    STYLE_FIELD_NUMBER: _ClassVar[int]
    BODY_FIELD_NUMBER: _ClassVar[int]
    run_id: str
    action_id: str
    style: str
    body: str
    def __init__(self, run_id: _Optional[str] = ..., action_id: _Optional[str] = ..., style: _Optional[str] = ..., body: _Optional[str] = ...) -> None: ...

class CreateAnnotationResponse(_message.Message):
    __slots__ = ("annotation",)
    ANNOTATION_FIELD_NUMBER: _ClassVar[int]
    annotation: Annotation
    def __init__(self, annotation: _Optional[_Union[Annotation, _Mapping]] = ...) -> None: ...
