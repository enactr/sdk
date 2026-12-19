"""MetadataService control-plane resource clients (sync & async)."""

from __future__ import annotations

from enactr._convert import metadata_from_proto
from enactr.proto.enactr.v1 import metadata_pb2
from enactr.raw import AsyncRawMetadataService, RawMetadataService
from enactr.types import Metadata, validate_flow_ref, validate_metadata_key


class MetadataResource:
    """Synchronous client for enactr.v1.MetadataService."""

    def __init__(self, raw: RawMetadataService) -> None:
        self._raw = raw

    def get(self, flow_ref: str, key: str, *, scope: str | None = None) -> Metadata:
        validate_flow_ref(flow_ref)
        validate_metadata_key(key)
        req = metadata_pb2.GetMetadataRequest(flow_ref=flow_ref, key=key)
        if scope is not None:
            req.scope = scope
        resp = self._raw.get_metadata(req)
        return metadata_from_proto(resp.metadata)

    def list(self, flow_ref: str, *, scope: str | None = None) -> list[Metadata]:
        validate_flow_ref(flow_ref)
        req = metadata_pb2.ListMetadataRequest(flow_ref=flow_ref)
        if scope is not None:
            req.scope = scope
        resp = self._raw.list_metadata(req)
        return [metadata_from_proto(m) for m in resp.metadata]

    def delete(self, flow_ref: str, key: str, *, scope: str | None = None) -> None:
        validate_flow_ref(flow_ref)
        validate_metadata_key(key)
        req = metadata_pb2.DeleteMetadataRequest(flow_ref=flow_ref, key=key)
        if scope is not None:
            req.scope = scope
        self._raw.delete_metadata(req)


class AsyncMetadataResource:
    """Asynchronous client for enactr.v1.MetadataService."""

    def __init__(self, raw: AsyncRawMetadataService) -> None:
        self._raw = raw

    async def get(self, flow_ref: str, key: str, *, scope: str | None = None) -> Metadata:
        validate_flow_ref(flow_ref)
        validate_metadata_key(key)
        req = metadata_pb2.GetMetadataRequest(flow_ref=flow_ref, key=key)
        if scope is not None:
            req.scope = scope
        resp = await self._raw.get_metadata(req)
        return metadata_from_proto(resp.metadata)

    async def list(self, flow_ref: str, *, scope: str | None = None) -> list[Metadata]:
        validate_flow_ref(flow_ref)
        req = metadata_pb2.ListMetadataRequest(flow_ref=flow_ref)
        if scope is not None:
            req.scope = scope
        resp = await self._raw.list_metadata(req)
        return [metadata_from_proto(m) for m in resp.metadata]

    async def delete(self, flow_ref: str, key: str, *, scope: str | None = None) -> None:
        validate_flow_ref(flow_ref)
        validate_metadata_key(key)
        req = metadata_pb2.DeleteMetadataRequest(flow_ref=flow_ref, key=key)
        if scope is not None:
            req.scope = scope
        await self._raw.delete_metadata(req)
