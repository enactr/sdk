"""Lazy synchronous and asynchronous keyset pagination helpers."""

from __future__ import annotations

from collections.abc import AsyncIterator, Awaitable, Callable, Iterator, Sequence
from typing import TypeVar

_T = TypeVar("_T")


def iter_page_token(
    fetch_page: Callable[[str], tuple[Sequence[_T], str]],
) -> Iterator[_T]:
    """Lazily iterate cursor-token paginated resources (ListFlows, ListRuns)."""
    token = ""
    while True:
        items, next_token = fetch_page(token)
        if items:
            yield from items
        if not next_token or next_token == token:
            return
        token = next_token


async def aiter_page_token(
    fetch_page: Callable[[str], Awaitable[tuple[Sequence[_T], str]]],
) -> AsyncIterator[_T]:
    """Lazily iterate cursor-token paginated resources asynchronously."""
    token = ""
    while True:
        items, next_token = await fetch_page(token)
        for item in items:
            yield item
        if not next_token or next_token == token:
            return
        token = next_token


def iter_before_id(
    fetch_page: Callable[[int], Sequence[_T]],
    *,
    get_id: Callable[[_T], int],
    limit: int,
) -> Iterator[_T]:
    """Lazily iterate descending-ID paginated resources (ListSecretEvents)."""
    before_id = 0
    while True:
        items = fetch_page(before_id)
        if not items:
            return
        yield from items
        if len(items) < limit:
            return
        next_before = get_id(items[-1])
        if next_before <= 0 or (before_id > 0 and next_before >= before_id):
            return
        before_id = next_before


async def aiter_before_id(
    fetch_page: Callable[[int], Awaitable[Sequence[_T]]],
    *,
    get_id: Callable[[_T], int],
    limit: int,
) -> AsyncIterator[_T]:
    """Lazily iterate descending-ID paginated resources asynchronously."""
    before_id = 0
    while True:
        items = await fetch_page(before_id)
        if not items:
            return
        for item in items:
            yield item
        if len(items) < limit:
            return
        next_before = get_id(items[-1])
        if next_before <= 0 or (before_id > 0 and next_before >= before_id):
            return
        before_id = next_before
