"""VariableService control-plane resource clients (sync & async)."""

from __future__ import annotations

from enactr._convert import variable_from_proto
from enactr.proto.enactr.v1 import variable_pb2
from enactr.raw import AsyncRawVariableService, RawVariableService
from enactr.types import WorkspaceVariable, validate_variable_payload


class VariablesResource:
    """Synchronous client for enactr.v1.VariableService."""

    def __init__(self, raw: RawVariableService) -> None:
        self._raw = raw

    def put(self, name: str, value: str) -> WorkspaceVariable:
        validate_variable_payload(name, value)
        resp = self._raw.put_variable(variable_pb2.PutVariableRequest(name=name, value=value))
        return variable_from_proto(resp.variable)

    def get(self, name: str) -> WorkspaceVariable:
        resp = self._raw.get_variable(variable_pb2.GetVariableRequest(name=name))
        return variable_from_proto(resp.variable)

    def list(self) -> list[WorkspaceVariable]:
        resp = self._raw.list_variables(variable_pb2.ListVariablesRequest())
        return [variable_from_proto(v) for v in resp.variables]

    def delete(self, name: str) -> None:
        self._raw.delete_variable(variable_pb2.DeleteVariableRequest(name=name))


class AsyncVariablesResource:
    """Asynchronous client for enactr.v1.VariableService."""

    def __init__(self, raw: AsyncRawVariableService) -> None:
        self._raw = raw

    async def put(self, name: str, value: str) -> WorkspaceVariable:
        validate_variable_payload(name, value)
        resp = await self._raw.put_variable(variable_pb2.PutVariableRequest(name=name, value=value))
        return variable_from_proto(resp.variable)

    async def get(self, name: str) -> WorkspaceVariable:
        resp = await self._raw.get_variable(variable_pb2.GetVariableRequest(name=name))
        return variable_from_proto(resp.variable)

    async def list(self) -> list[WorkspaceVariable]:
        resp = await self._raw.list_variables(variable_pb2.ListVariablesRequest())
        return [variable_from_proto(v) for v in resp.variables]

    async def delete(self, name: str) -> None:
        await self._raw.delete_variable(variable_pb2.DeleteVariableRequest(name=name))
