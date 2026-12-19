from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from typing import ClassVar as _ClassVar, Iterable as _Iterable, Mapping as _Mapping, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class FlowHealth(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    FLOW_HEALTH_UNSPECIFIED: _ClassVar[FlowHealth]
    FLOW_HEALTH_RUNNING: _ClassVar[FlowHealth]
    FLOW_HEALTH_PASSING: _ClassVar[FlowHealth]
    FLOW_HEALTH_FAILING: _ClassVar[FlowHealth]
    FLOW_HEALTH_BLOCKED: _ClassVar[FlowHealth]

class FlowSort(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    FLOW_SORT_UNSPECIFIED: _ClassVar[FlowSort]
    FLOW_SORT_NAME: _ClassVar[FlowSort]
    FLOW_SORT_LAST_RUN: _ClassVar[FlowSort]
FLOW_HEALTH_UNSPECIFIED: FlowHealth
FLOW_HEALTH_RUNNING: FlowHealth
FLOW_HEALTH_PASSING: FlowHealth
FLOW_HEALTH_FAILING: FlowHealth
FLOW_HEALTH_BLOCKED: FlowHealth
FLOW_SORT_UNSPECIFIED: FlowSort
FLOW_SORT_NAME: FlowSort
FLOW_SORT_LAST_RUN: FlowSort

class Flow(_message.Message):
    __slots__ = ("id", "created_at", "updated_at", "workspace_id", "concurrency", "health", "last_run_at", "last_run_number", "next_scheduled_at", "scheduled", "source", "owner", "repo", "path", "file", "display_name", "on_default_branch", "state", "flow_ref")
    ID_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    UPDATED_AT_FIELD_NUMBER: _ClassVar[int]
    WORKSPACE_ID_FIELD_NUMBER: _ClassVar[int]
    CONCURRENCY_FIELD_NUMBER: _ClassVar[int]
    HEALTH_FIELD_NUMBER: _ClassVar[int]
    LAST_RUN_AT_FIELD_NUMBER: _ClassVar[int]
    LAST_RUN_NUMBER_FIELD_NUMBER: _ClassVar[int]
    NEXT_SCHEDULED_AT_FIELD_NUMBER: _ClassVar[int]
    SCHEDULED_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    OWNER_FIELD_NUMBER: _ClassVar[int]
    REPO_FIELD_NUMBER: _ClassVar[int]
    PATH_FIELD_NUMBER: _ClassVar[int]
    FILE_FIELD_NUMBER: _ClassVar[int]
    DISPLAY_NAME_FIELD_NUMBER: _ClassVar[int]
    ON_DEFAULT_BRANCH_FIELD_NUMBER: _ClassVar[int]
    STATE_FIELD_NUMBER: _ClassVar[int]
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    id: str
    created_at: _timestamp_pb2.Timestamp
    updated_at: _timestamp_pb2.Timestamp
    workspace_id: str
    concurrency: int
    health: FlowHealth
    last_run_at: _timestamp_pb2.Timestamp
    last_run_number: int
    next_scheduled_at: _timestamp_pb2.Timestamp
    scheduled: bool
    source: str
    owner: str
    repo: str
    path: str
    file: str
    display_name: str
    on_default_branch: bool
    state: str
    flow_ref: str
    def __init__(self, id: _Optional[str] = ..., created_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., updated_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., workspace_id: _Optional[str] = ..., concurrency: _Optional[int] = ..., health: _Optional[_Union[FlowHealth, str]] = ..., last_run_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., last_run_number: _Optional[int] = ..., next_scheduled_at: _Optional[_Union[_timestamp_pb2.Timestamp, _Mapping]] = ..., scheduled: bool = ..., source: _Optional[str] = ..., owner: _Optional[str] = ..., repo: _Optional[str] = ..., path: _Optional[str] = ..., file: _Optional[str] = ..., display_name: _Optional[str] = ..., on_default_branch: bool = ..., state: _Optional[str] = ..., flow_ref: _Optional[str] = ...) -> None: ...

class PutFlowRequest(_message.Message):
    __slots__ = ("flow_ref", "content")
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    CONTENT_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    content: str
    def __init__(self, flow_ref: _Optional[str] = ..., content: _Optional[str] = ...) -> None: ...

class PutFlowResponse(_message.Message):
    __slots__ = ("flow", "sha")
    FLOW_FIELD_NUMBER: _ClassVar[int]
    SHA_FIELD_NUMBER: _ClassVar[int]
    flow: Flow
    sha: str
    def __init__(self, flow: _Optional[_Union[Flow, _Mapping]] = ..., sha: _Optional[str] = ...) -> None: ...

class GetFlowSourceRequest(_message.Message):
    __slots__ = ("flow_ref",)
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    def __init__(self, flow_ref: _Optional[str] = ...) -> None: ...

class GetFlowSourceResponse(_message.Message):
    __slots__ = ("content", "sha")
    CONTENT_FIELD_NUMBER: _ClassVar[int]
    SHA_FIELD_NUMBER: _ClassVar[int]
    content: str
    sha: str
    def __init__(self, content: _Optional[str] = ..., sha: _Optional[str] = ...) -> None: ...

class DeleteFlowRequest(_message.Message):
    __slots__ = ("flow_ref",)
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    def __init__(self, flow_ref: _Optional[str] = ...) -> None: ...

class DeleteFlowResponse(_message.Message):
    __slots__ = ()
    def __init__(self) -> None: ...

class DisableFlowRequest(_message.Message):
    __slots__ = ("flow_ref", "reason")
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    reason: str
    def __init__(self, flow_ref: _Optional[str] = ..., reason: _Optional[str] = ...) -> None: ...

class DisableFlowResponse(_message.Message):
    __slots__ = ("flow",)
    FLOW_FIELD_NUMBER: _ClassVar[int]
    flow: Flow
    def __init__(self, flow: _Optional[_Union[Flow, _Mapping]] = ...) -> None: ...

class EnableFlowRequest(_message.Message):
    __slots__ = ("flow_ref",)
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    def __init__(self, flow_ref: _Optional[str] = ...) -> None: ...

class EnableFlowResponse(_message.Message):
    __slots__ = ("flow",)
    FLOW_FIELD_NUMBER: _ClassVar[int]
    flow: Flow
    def __init__(self, flow: _Optional[_Union[Flow, _Mapping]] = ...) -> None: ...

class GetFlowRequest(_message.Message):
    __slots__ = ("flow_ref",)
    FLOW_REF_FIELD_NUMBER: _ClassVar[int]
    flow_ref: str
    def __init__(self, flow_ref: _Optional[str] = ...) -> None: ...

class GetFlowResponse(_message.Message):
    __slots__ = ("flow",)
    FLOW_FIELD_NUMBER: _ClassVar[int]
    flow: Flow
    def __init__(self, flow: _Optional[_Union[Flow, _Mapping]] = ...) -> None: ...

class ListFlowsRequest(_message.Message):
    __slots__ = ("page_size", "page_token", "query", "health", "idle_days", "sort", "repository_ref")
    PAGE_SIZE_FIELD_NUMBER: _ClassVar[int]
    PAGE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    QUERY_FIELD_NUMBER: _ClassVar[int]
    HEALTH_FIELD_NUMBER: _ClassVar[int]
    IDLE_DAYS_FIELD_NUMBER: _ClassVar[int]
    SORT_FIELD_NUMBER: _ClassVar[int]
    REPOSITORY_REF_FIELD_NUMBER: _ClassVar[int]
    page_size: int
    page_token: str
    query: str
    health: _containers.RepeatedScalarFieldContainer[FlowHealth]
    idle_days: int
    sort: FlowSort
    repository_ref: str
    def __init__(self, page_size: _Optional[int] = ..., page_token: _Optional[str] = ..., query: _Optional[str] = ..., health: _Optional[_Iterable[_Union[FlowHealth, str]]] = ..., idle_days: _Optional[int] = ..., sort: _Optional[_Union[FlowSort, str]] = ..., repository_ref: _Optional[str] = ...) -> None: ...

class ListFlowsResponse(_message.Message):
    __slots__ = ("flows", "next_page_token", "total_count")
    FLOWS_FIELD_NUMBER: _ClassVar[int]
    NEXT_PAGE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    TOTAL_COUNT_FIELD_NUMBER: _ClassVar[int]
    flows: _containers.RepeatedCompositeFieldContainer[Flow]
    next_page_token: str
    total_count: int
    def __init__(self, flows: _Optional[_Iterable[_Union[Flow, _Mapping]]] = ..., next_page_token: _Optional[str] = ..., total_count: _Optional[int] = ...) -> None: ...
