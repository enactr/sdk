from enactr.proto.enactr.v1 import metadata_pb2 as _metadata_pb2
from enactr.proto.enactr.v1 import run_pb2 as _run_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from typing import ClassVar as _ClassVar, Iterable as _Iterable, Mapping as _Mapping, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class UploadActionsRequest(_message.Message):
    __slots__ = ("run_id", "action_id", "actions_yaml")
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    ACTION_ID_FIELD_NUMBER: _ClassVar[int]
    ACTIONS_YAML_FIELD_NUMBER: _ClassVar[int]
    run_id: str
    action_id: str
    actions_yaml: str
    def __init__(self, run_id: _Optional[str] = ..., action_id: _Optional[str] = ..., actions_yaml: _Optional[str] = ...) -> None: ...

class UploadActionsResponse(_message.Message):
    __slots__ = ("actions_created", "inserted_actions")
    ACTIONS_CREATED_FIELD_NUMBER: _ClassVar[int]
    INSERTED_ACTIONS_FIELD_NUMBER: _ClassVar[int]
    actions_created: int
    inserted_actions: _containers.RepeatedCompositeFieldContainer[_run_pb2.Action]
    def __init__(self, actions_created: _Optional[int] = ..., inserted_actions: _Optional[_Iterable[_Union[_run_pb2.Action, _Mapping]]] = ...) -> None: ...

class SetMetadataRequest(_message.Message):
    __slots__ = ("key", "value")
    KEY_FIELD_NUMBER: _ClassVar[int]
    VALUE_FIELD_NUMBER: _ClassVar[int]
    key: str
    value: str
    def __init__(self, key: _Optional[str] = ..., value: _Optional[str] = ...) -> None: ...

class SetMetadataResponse(_message.Message):
    __slots__ = ("metadata",)
    METADATA_FIELD_NUMBER: _ClassVar[int]
    metadata: _metadata_pb2.Metadata
    def __init__(self, metadata: _Optional[_Union[_metadata_pb2.Metadata, _Mapping]] = ...) -> None: ...
