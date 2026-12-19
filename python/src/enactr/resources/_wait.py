"""Adaptive run polling helpers shared by sync and async RunsResource.wait()."""

from __future__ import annotations

import inspect
import math
import random
from collections.abc import Awaitable, Callable
from typing import Any

from enactr.errors import InvalidArgumentError, UnavailableError
from enactr.types import RunAction, RunSnapshot


def _validate_wait_params(
    *,
    timeout: float | None,
    poll_interval: float,
    max_poll_interval: float,
) -> None:
    if (
        isinstance(poll_interval, bool)
        or not isinstance(poll_interval, (int, float))
        or not math.isfinite(poll_interval)
        or poll_interval <= 0
    ):
        raise InvalidArgumentError(f"poll_interval must be > 0, got {poll_interval!r}")
    if (
        isinstance(max_poll_interval, bool)
        or not isinstance(max_poll_interval, (int, float))
        or not math.isfinite(max_poll_interval)
        or max_poll_interval <= 0
    ):
        raise InvalidArgumentError(f"max_poll_interval must be > 0, got {max_poll_interval!r}")
    if timeout is not None and (
        isinstance(timeout, bool)
        or not isinstance(timeout, (int, float))
        or not math.isfinite(timeout)
        or timeout < 0
    ):
        raise InvalidArgumentError(f"timeout must be >= 0 or None, got {timeout!r}")


def snapshot_fingerprint(snap: RunSnapshot) -> tuple[str, tuple[tuple[str, str], ...]]:
    action_states = tuple(
        (entry.action.id, entry.action.state)
        for entry in snap.graph.entries
        if entry.action is not None
    )
    return snap.run.state, action_states


def blocked_actions(snap: RunSnapshot) -> list[RunAction]:
    return [
        entry.action
        for entry in snap.graph.entries
        if entry.action is not None and entry.action.state == "blocked"
    ]


def is_blocked(snap: RunSnapshot) -> bool:
    return snap.run.state == "blocked" or bool(blocked_actions(snap))


def next_poll_delay(elapsed: float, poll_interval: float, max_poll_interval: float) -> float:
    if elapsed < 30.0:
        base = poll_interval
    elif elapsed < 120.0:
        base = max(poll_interval, 2.0)
    else:
        base = max(poll_interval, 5.0)
    jittered = base * random.uniform(0.8, 1.2)
    return max(0.0, min(jittered, max_poll_interval))


def wait_sync(
    fetch: Callable[[float | None], RunSnapshot],
    *,
    run_label: str,
    timeout: float | None,
    poll_interval: float,
    max_poll_interval: float,
    stop_on_blocked: bool,
    on_update: Callable[[RunSnapshot], None] | None,
    on_blocked_action: Callable[[RunAction], None] | None,
    clock: Callable[[], float],
    sleep: Callable[[float], None],
) -> RunSnapshot:
    _validate_wait_params(
        timeout=timeout,
        poll_interval=poll_interval,
        max_poll_interval=max_poll_interval,
    )
    started = clock()
    deadline = None if timeout is None else started + timeout
    last_fp: tuple[str, tuple[tuple[str, str], ...]] | None = None
    notified_blocked: set[str] = set()

    while True:
        call_timeout: float | None = None
        if deadline is not None:
            remaining = deadline - clock()
            if remaining <= 0:
                raise UnavailableError(f"Timed out waiting for {run_label}", code="deadline_exceeded")
            call_timeout = remaining

        try:
            snap = fetch(call_timeout)
        except UnavailableError as exc:
            if deadline is not None and clock() >= deadline:
                raise UnavailableError(
                    f"Timed out waiting for {run_label}", code="deadline_exceeded"
                ) from exc
            raise

        fp = snapshot_fingerprint(snap)
        if fp != last_fp:
            last_fp = fp
            if on_update is not None:
                on_update(snap)

        if on_blocked_action is not None:
            for act in blocked_actions(snap):
                if act.id not in notified_blocked:
                    notified_blocked.add(act.id)
                    on_blocked_action(act)

        if snap.run.is_terminal:
            return snap
        if stop_on_blocked and is_blocked(snap):
            return snap

        now = clock()
        if deadline is not None and now >= deadline:
            raise UnavailableError(f"Timed out waiting for {run_label}", code="deadline_exceeded")

        delay = next_poll_delay(now - started, poll_interval, max_poll_interval)
        if deadline is not None:
            delay = min(delay, max(0.0, deadline - now))
        sleep(delay)


async def wait_async(
    fetch: Callable[[float | None], Awaitable[RunSnapshot]],
    *,
    run_label: str,
    timeout: float | None,
    poll_interval: float,
    max_poll_interval: float,
    stop_on_blocked: bool,
    on_update: Callable[[RunSnapshot], Any] | None,
    on_blocked_action: Callable[[RunAction], Any] | None,
    clock: Callable[[], float],
    sleep: Callable[[float], Awaitable[None]],
) -> RunSnapshot:
    _validate_wait_params(
        timeout=timeout,
        poll_interval=poll_interval,
        max_poll_interval=max_poll_interval,
    )
    started = clock()
    deadline = None if timeout is None else started + timeout
    last_fp: tuple[str, tuple[tuple[str, str], ...]] | None = None
    notified_blocked: set[str] = set()

    while True:
        call_timeout: float | None = None
        if deadline is not None:
            remaining = deadline - clock()
            if remaining <= 0:
                raise UnavailableError(f"Timed out waiting for {run_label}", code="deadline_exceeded")
            call_timeout = remaining

        try:
            snap = await fetch(call_timeout)
        except UnavailableError as exc:
            if deadline is not None and clock() >= deadline:
                raise UnavailableError(
                    f"Timed out waiting for {run_label}", code="deadline_exceeded"
                ) from exc
            raise

        fp = snapshot_fingerprint(snap)
        if fp != last_fp:
            last_fp = fp
            if on_update is not None:
                res = on_update(snap)
                if inspect.isawaitable(res):
                    await res

        if on_blocked_action is not None:
            for act in blocked_actions(snap):
                if act.id not in notified_blocked:
                    notified_blocked.add(act.id)
                    res = on_blocked_action(act)
                    if inspect.isawaitable(res):
                        await res

        if snap.run.is_terminal:
            return snap
        if stop_on_blocked and is_blocked(snap):
            return snap

        now = clock()
        if deadline is not None and now >= deadline:
            raise UnavailableError(f"Timed out waiting for {run_label}", code="deadline_exceeded")

        delay = next_poll_delay(now - started, poll_interval, max_poll_interval)
        if deadline is not None:
            delay = min(delay, max(0.0, deadline - now))
        await sleep(delay)
