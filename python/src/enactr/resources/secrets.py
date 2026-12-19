"""SecretService control-plane resource clients (sync & async) with descending before_id pagination."""

from __future__ import annotations

from collections.abc import AsyncIterator, Iterator

from enactr._convert import secret_event_from_proto, secret_from_proto
from enactr.pagination import aiter_before_id, iter_before_id
from enactr.proto.enactr.v1 import secret_pb2
from enactr.raw import AsyncRawSecretService, RawSecretService
from enactr.types import (
    WorkspaceSecret,
    WorkspaceSecretEvent,
    validate_secret_payload,
)


class SecretsResource:
    """Synchronous client for enactr.v1.SecretService."""

    def __init__(self, raw: RawSecretService) -> None:
        self._raw = raw

    def put(self, name: str, value: str | bytes) -> WorkspaceSecret:
        raw_bytes = validate_secret_payload(name, value)
        resp = self._raw.put_secret(secret_pb2.PutSecretRequest(name=name, value=raw_bytes))
        return secret_from_proto(resp.secret)

    def list(self) -> list[WorkspaceSecret]:
        resp = self._raw.list_secrets(secret_pb2.ListSecretsRequest())
        return [secret_from_proto(s) for s in resp.secrets]

    def delete(self, name: str) -> None:
        self._raw.delete_secret(secret_pb2.DeleteSecretRequest(name=name))

    def iter_events(
        self,
        *,
        name: str = "",
        page_size: int = 50,
    ) -> Iterator[WorkspaceSecretEvent]:
        limit = max(1, min(page_size, 200))

        def fetch(before_id: int) -> list[WorkspaceSecretEvent]:
            resp = self._raw.list_secret_events(
                secret_pb2.ListSecretEventsRequest(name=name, limit=limit, before_id=before_id)
            )
            return [secret_event_from_proto(ev) for ev in resp.events]

        return iter_before_id(fetch, get_id=lambda ev: ev.id, limit=limit)


class AsyncSecretsResource:
    """Asynchronous client for enactr.v1.SecretService."""

    def __init__(self, raw: AsyncRawSecretService) -> None:
        self._raw = raw

    async def put(self, name: str, value: str | bytes) -> WorkspaceSecret:
        raw_bytes = validate_secret_payload(name, value)
        resp = await self._raw.put_secret(secret_pb2.PutSecretRequest(name=name, value=raw_bytes))
        return secret_from_proto(resp.secret)

    async def list(self) -> list[WorkspaceSecret]:
        resp = await self._raw.list_secrets(secret_pb2.ListSecretsRequest())
        return [secret_from_proto(s) for s in resp.secrets]

    async def delete(self, name: str) -> None:
        await self._raw.delete_secret(secret_pb2.DeleteSecretRequest(name=name))

    def iter_events(
        self,
        *,
        name: str = "",
        page_size: int = 50,
    ) -> AsyncIterator[WorkspaceSecretEvent]:
        limit = max(1, min(page_size, 200))

        async def fetch(before_id: int) -> list[WorkspaceSecretEvent]:
            resp = await self._raw.list_secret_events(
                secret_pb2.ListSecretEventsRequest(name=name, limit=limit, before_id=before_id)
            )
            return [secret_event_from_proto(ev) for ev in resp.events]

        return aiter_before_id(fetch, get_id=lambda ev: ev.id, limit=limit)
