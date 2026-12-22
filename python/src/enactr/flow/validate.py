"""Offline structural validation for Enactr Flow definitions and dynamic action slices."""

from __future__ import annotations

import re
from collections import deque
from collections.abc import Sequence
from typing import TYPE_CHECKING

from enactr.errors import FlowValidationError
from enactr.flow.actions import (
    Action,
    AiAction,
    BlockAction,
    CommandAction,
    GroupAction,
    HelmAction,
    InputAction,
    KustomizeAction,
    TaskAction,
    TerraformAction,
    TriggerAction,
)
from enactr.flow.config import NotifyRule, Permissions
from enactr.flow.specs import ApproveConfig, DependencyRef

if TYPE_CHECKING:
    from enactr.flow.serialize import Flow

MAX_COMPILED_ACTIONS = 500
MAX_INPUTS = 25
MAX_METADATA_IMPORTS = 64
MAX_NOTIFY_RULES = 10
MAX_NOTIFY_TITLE_BYTES = 256
MAX_NOTIFY_MESSAGE_BYTES = 4096
MAX_NOTIFY_DATA_KEYS = 32
MAX_CONCURRENCY_GROUP_LEN = 200

_ACTION_KEY_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$")
_CHANNEL_RE = re.compile(r"^[a-z0-9][a-z0-9_-]{0,62}$")
_DURATION_RE = re.compile(r"^([0-9]+[hms])+$")
_DEPLOY_MODES = frozenset({"apply", "plan", "destroy"})
_TERRAFORM_ENGINES = frozenset({"terraform", "opentofu"})
_AI_MODES = frozenset({"read", "mutate"})
_PERMISSION_LEVELS = frozenset({"read", "write", "none"})
_PERMISSION_SCOPES: dict[str, str] = {
    "actions": "actions",
    "checks": "checks",
    "contents": "contents",
    "deployments": "deployments",
    "discussions": "discussions",
    "environments": "environments",
    "issues": "issues",
    "metadata": "metadata",
    "packages": "packages",
    "pages": "pages",
    "pull-requests": "pull_requests",
    "pull_requests": "pull_requests",
    "security-events": "security_events",
    "security_events": "security_events",
    "statuses": "statuses",
}
_NOTIFY_EVENTS = frozenset(
    {"started", "succeeded", "failed", "soft_failed", "canceled", "blocked", "recovered", "approval_required"}
)


def _validate_duration(value: str | None, *, field_name: str, scope: str) -> None:
    if value is not None and not _DURATION_RE.fullmatch(value):
        raise FlowValidationError(
            f"{scope}: invalid {field_name} {value!r} (expected non-negative h/m/s duration like '30m' or '1h30m')"
        )


def _validate_positive_int(value: int | None, *, field_name: str, scope: str, minimum: int = 1) -> None:
    if value is None:
        return
    if isinstance(value, bool) or not isinstance(value, int) or value < minimum:
        raise FlowValidationError(f"{scope}: {field_name} must be an integer >= {minimum}, got {value!r}")


def _validate_notify_rules(rules: Sequence[NotifyRule], *, scope: str) -> None:
    if len(rules) > MAX_NOTIFY_RULES:
        raise FlowValidationError(f"{scope}: notify has {len(rules)} rules (max {MAX_NOTIFY_RULES})")
    for idx, rule in enumerate(rules):
        if not rule.channel or not _CHANNEL_RE.fullmatch(rule.channel):
            raise FlowValidationError(f"{scope}: notify[{idx}].channel {rule.channel!r} is invalid")
        for ev in rule.on:
            if ev not in _NOTIFY_EVENTS:
                raise FlowValidationError(f"{scope}: notify[{idx}].on contains unknown event {ev!r}")
        if rule.title is not None and len(rule.title.encode("utf-8")) > MAX_NOTIFY_TITLE_BYTES:
            raise FlowValidationError(f"{scope}: notify[{idx}].title exceeds {MAX_NOTIFY_TITLE_BYTES} bytes")
        if rule.message is not None and len(rule.message.encode("utf-8")) > MAX_NOTIFY_MESSAGE_BYTES:
            raise FlowValidationError(f"{scope}: notify[{idx}].message exceeds {MAX_NOTIFY_MESSAGE_BYTES} bytes")
        if len(rule.data) > MAX_NOTIFY_DATA_KEYS:
            raise FlowValidationError(
                f"{scope}: notify[{idx}].data has {len(rule.data)} entries (max {MAX_NOTIFY_DATA_KEYS})"
            )


def _is_approve_enabled(approve: bool | ApproveConfig | None) -> bool:
    return approve is True or isinstance(approve, ApproveConfig)


def _dep_key(dep: str | DependencyRef) -> str:
    return dep.action if isinstance(dep, DependencyRef) else dep


def _collect_actions(
    actions: Sequence[Action],
    flat: list[Action],
    *,
    in_group: bool = False,
) -> None:
    for action in actions:
        flat.append(action)
        if isinstance(action, GroupAction):
            if in_group:
                raise FlowValidationError(f"Nested GroupAction {action.group!r} is not supported")
            if not action.group or not action.group.strip():
                raise FlowValidationError("GroupAction.group must not be empty")
            if not action.actions:
                raise FlowValidationError(
                    f"GroupAction {action.group!r} must contain at least one child action"
                )
            _collect_actions(action.actions, flat, in_group=True)


def _validate_permissions(perms: Permissions | None, *, scope: str) -> None:
    if perms is None:
        return
    if isinstance(perms, str):
        if perms not in ("read-all", "write-all"):
            raise FlowValidationError(
                f"{scope}.permissions: invalid shorthand {perms!r} (expected 'read-all' or 'write-all')"
            )
        return
    if not isinstance(perms, dict):
        raise FlowValidationError(
            f"{scope}.permissions: expected 'read-all', 'write-all', or a scope dict, got {type(perms).__name__}"
        )
    seen: set[str] = set()
    for key, level in perms.items():
        if key in ("id-token", "id_token"):
            raise FlowValidationError(
                f'{scope}.permissions: "id-token" is not a supported GitHub App installation permission'
            )
        canonical = _PERMISSION_SCOPES.get(key)
        if canonical is None:
            raise FlowValidationError(f"{scope}.permissions: unknown permission scope {key!r}")
        if canonical in seen:
            raise FlowValidationError(f"{scope}.permissions: duplicate permission scope {canonical!r}")
        seen.add(canonical)
        if not isinstance(level, str) or level not in _PERMISSION_LEVELS:
            raise FlowValidationError(
                f"{scope}.permissions.{key}: invalid level {level!r} (expected 'read', 'write', or 'none')"
            )


def _validate_task_fields(action: TaskAction, label: str) -> None:
    _validate_duration(action.timeout, field_name="timeout", scope=label)
    if action.concurrency is not None:
        _validate_positive_int(action.concurrency, field_name="concurrency", scope=label)
        if not action.concurrency_group or not action.concurrency_group.strip():
            raise FlowValidationError(f"{label}: concurrency > 0 requires a non-empty concurrency_group")
    if action.concurrency_group is not None and len(action.concurrency_group) > MAX_CONCURRENCY_GROUP_LEN:
        raise FlowValidationError(
            f"{label}: concurrency_group exceeds {MAX_CONCURRENCY_GROUP_LEN} characters"
        )
    _validate_permissions(action.permissions, scope=label)


def _validate_single_action(action: Action, label: str) -> None:
    _validate_notify_rules(action.notify, scope=label)
    if isinstance(action, TaskAction):
        _validate_task_fields(action, label)

    if isinstance(action, CommandAction):
        if action.uses and action.remote:
            raise FlowValidationError(f"{label}: 'uses' and 'remote' are mutually exclusive on CommandAction")
        if isinstance(action.command, str):
            if not action.command.strip():
                raise FlowValidationError(f"{label}: CommandAction.command must not be empty")
        elif not action.command or any(not isinstance(c, str) or not c.strip() for c in action.command):
            raise FlowValidationError(f"{label}: CommandAction.command list must contain non-empty commands")
        _validate_positive_int(action.parallelism, field_name="parallelism", scope=label)
    elif isinstance(action, HelmAction):
        if not action.helm.release or not action.helm.release.strip():
            raise FlowValidationError(f"{label}: HelmSpec.release must not be empty")
        if not action.helm.chart or not action.helm.chart.strip():
            raise FlowValidationError(f"{label}: HelmSpec.chart must not be empty")
        if action.helm.mode is not None and action.helm.mode not in _DEPLOY_MODES:
            raise FlowValidationError(f"{label}: invalid HelmSpec.mode {action.helm.mode!r}")
        if action.helm.mode == "plan" and _is_approve_enabled(action.helm.approve):
            raise FlowValidationError(f"{label}: HelmAction cannot combine mode='plan' with approve enabled")
        _validate_duration(action.helm.timeout, field_name="helm.timeout", scope=label)
        _validate_positive_int(action.helm.history_max, field_name="helm.history_max", scope=label, minimum=0)
    elif isinstance(action, TerraformAction):
        if action.terraform.engine is not None and action.terraform.engine not in _TERRAFORM_ENGINES:
            raise FlowValidationError(f"{label}: invalid TerraformSpec.engine {action.terraform.engine!r}")
        if action.terraform.mode is not None and action.terraform.mode not in _DEPLOY_MODES:
            raise FlowValidationError(f"{label}: invalid TerraformSpec.mode {action.terraform.mode!r}")
        if action.terraform.mode == "plan" and _is_approve_enabled(action.terraform.approve):
            raise FlowValidationError(
                f"{label}: TerraformAction cannot combine mode='plan' with approve enabled"
            )
        _validate_duration(action.terraform.lock_timeout, field_name="terraform.lock_timeout", scope=label)
        _validate_positive_int(action.terraform.parallelism, field_name="terraform.parallelism", scope=label)
    elif isinstance(action, KustomizeAction):
        if action.kustomize.mode is not None and action.kustomize.mode not in _DEPLOY_MODES:
            raise FlowValidationError(f"{label}: invalid KustomizeSpec.mode {action.kustomize.mode!r}")
        if action.kustomize.mode == "plan" and _is_approve_enabled(action.kustomize.approve):
            raise FlowValidationError(
                f"{label}: KustomizeAction cannot combine mode='plan' with approve enabled"
            )
        _validate_duration(action.kustomize.timeout, field_name="kustomize.timeout", scope=label)
    elif isinstance(action, AiAction):
        if not action.ai.model or not action.ai.model.strip():
            raise FlowValidationError(f"{label}: AiSpec.model must not be empty")
        if action.ai.mode is not None and action.ai.mode not in _AI_MODES:
            raise FlowValidationError(f"{label}: invalid AiSpec.mode {action.ai.mode!r}")
        _validate_duration(action.ai.tool_timeout, field_name="ai.tool_timeout", scope=label)
        _validate_duration(action.ai.max_wait, field_name="ai.max_wait", scope=label)
        _validate_positive_int(action.ai.max_tokens, field_name="ai.max_tokens", scope=label)
        _validate_positive_int(action.ai.max_turns, field_name="ai.max_turns", scope=label)
        _validate_positive_int(
            action.ai.max_tool_output_bytes, field_name="ai.max_tool_output_bytes", scope=label
        )
    elif isinstance(action, BlockAction):
        if not action.block or not action.block.strip():
            raise FlowValidationError(f"{label}: BlockAction.block must not be empty")
    elif isinstance(action, InputAction):
        if not action.input or not action.input.strip():
            raise FlowValidationError(f"{label}: InputAction.input must not be empty")
        if len(action.fields) > MAX_INPUTS:
            raise FlowValidationError(
                f"{label}: InputAction.fields has {len(action.fields)} fields (max {MAX_INPUTS})"
            )
    elif isinstance(action, TriggerAction):
        if not action.trigger or not action.trigger.strip():
            raise FlowValidationError(f"{label}: TriggerAction.trigger must not be empty")


def validate_actions(actions: Sequence[Action]) -> None:
    """Validate an action list offline in O(V + E): non-empty, unique valid keys, acyclic DAG, <= 500 cap."""
    if not actions:
        raise FlowValidationError("actions must contain at least one action")

    flat: list[Action] = []
    _collect_actions(actions, flat)

    if len(flat) > MAX_COMPILED_ACTIONS:
        raise FlowValidationError(
            f"Flow contains {len(flat)} actions, exceeding the limit of {MAX_COMPILED_ACTIONS}"
        )

    declared_keys: set[str] = set()
    for idx, action in enumerate(flat):
        label = f"action[{idx}] (key={action.key!r})" if action.key else f"action[{idx}]"
        if action.key is not None:
            if not _ACTION_KEY_RE.fullmatch(action.key):
                raise FlowValidationError(
                    f"{label}: invalid action key {action.key!r} (must match ^[A-Za-z0-9][A-Za-z0-9_-]{{0,127}}$)"
                )
            if action.key in declared_keys:
                raise FlowValidationError(f"Duplicate action key: {action.key!r}")
            declared_keys.add(action.key)
        _validate_single_action(action, label)

    dependents: dict[str, list[str]] = {k: [] for k in declared_keys}
    in_degree: dict[str, int] = {k: 0 for k in declared_keys}

    for idx, action in enumerate(flat):
        label = f"action[{idx}] (key={action.key!r})" if action.key else f"action[{idx}]"
        seen_deps: set[str] = set()
        for raw_dep in action.depends_on:
            dep = _dep_key(raw_dep)
            if not dep:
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
    """Validate a complete Flow definition offline."""
    if len(flow.inputs) > MAX_INPUTS:
        raise FlowValidationError(f"flow.inputs has {len(flow.inputs)} entries (max {MAX_INPUTS})")
    if len(flow.metadata) > MAX_METADATA_IMPORTS:
        raise FlowValidationError(
            f"flow.metadata has {len(flow.metadata)} imports (max {MAX_METADATA_IMPORTS})"
        )
    _validate_positive_int(flow.concurrency, field_name="concurrency", scope="flow")
    _validate_notify_rules(flow.notify, scope="flow")
    _validate_permissions(flow.permissions, scope="flow")

    if flow.storage is not None:
        names: set[str] = set()
        for backend in (*flow.storage.s3, *flow.storage.http, *flow.storage.local):
            if not backend.name or not backend.name.strip():
                raise FlowValidationError("Storage backend name must not be empty")
            if backend.name in names:
                raise FlowValidationError(f"Duplicate storage backend name: {backend.name!r}")
            names.add(backend.name)

    validate_actions(flow.actions)
