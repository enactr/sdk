"""Offline structural DAG validation for Enactr Flow definitions and dynamic action slices.

Semantic field validation, limits, and installation permission checks are
enforced server-side.
"""

from __future__ import annotations

from collections import deque
from collections.abc import Sequence
from typing import TYPE_CHECKING

from enactr.errors import FlowValidationError
from enactr.flow.actions import Action, GroupAction
from enactr.flow.specs import DependencyRef

if TYPE_CHECKING:
    from enactr.flow.serialize import Flow


def _dep_key(dep: str | DependencyRef) -> str:
    return dep.action if isinstance(dep, DependencyRef) else dep


def _collect_actions(actions: Sequence[Action], flat: list[Action]) -> None:
    for action in actions:
        flat.append(action)
        if isinstance(action, GroupAction):
            _collect_actions(action.actions, flat)


def validate_actions(actions: Sequence[Action]) -> None:
    """Validate structural DAG invariants offline in O(V + E): non-empty, unique keys, acyclic depends_on."""
    if not actions:
        raise FlowValidationError("actions must contain at least one action")

    flat: list[Action] = []
    _collect_actions(actions, flat)

    declared_keys: set[str] = set()
    for action in flat:
        if action.key is not None and action.key != "":
            if action.key in declared_keys:
                raise FlowValidationError(f"Duplicate action key: {action.key!r}")
            declared_keys.add(action.key)

    dependents: dict[str, list[str]] = {k: [] for k in declared_keys}
    in_degree: dict[str, int] = {k: 0 for k in declared_keys}

    for idx, action in enumerate(flat):
        label = f"action[{idx}] (key={action.key!r})" if action.key else f"action[{idx}]"
        seen_deps: set[str] = set()
        for raw_dep in action.depends_on:
            dep = _dep_key(raw_dep)
            if not dep or not dep.strip():
                raise FlowValidationError(f"{label}: depends_on contains an empty key")
            if dep not in declared_keys:
                raise FlowValidationError(f"{label}: depends_on references unknown key {dep!r}")
            if action.key and dep == action.key:
                raise FlowValidationError(f"{label}: action cannot depend on itself")
            if action.key and dep not in seen_deps:
                seen_deps.add(dep)
                dependents[dep].append(action.key)
                in_degree[action.key] += 1

    queue: deque[str] = deque(k for k, deg in in_degree.items() if deg == 0)
    visited = 0
    while queue:
        node = queue.popleft()
        visited += 1
        for nxt in dependents[node]:
            in_degree[nxt] -= 1
            if in_degree[nxt] == 0:
                queue.append(nxt)

    if visited != len(declared_keys):
        cyclic = sorted(k for k, deg in in_degree.items() if deg > 0)
        raise FlowValidationError(f"Action dependency cycle detected involving keys: {cyclic}")


def validate_flow(flow: Flow) -> None:
    """Validate structural DAG invariants of a Flow definition offline."""
    validate_actions(flow.actions)
