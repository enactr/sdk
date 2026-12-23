"""Forward-only Flow dataclass and canonical YAML/JSON serialization."""

from __future__ import annotations

import json
from collections.abc import Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import yaml

from enactr.flow._ser_config import (
    put_if,
    ser_checkout,
    ser_input_spec,
    ser_metadata_import,
    ser_notify_rule,
    ser_resource_spec,
    ser_storage,
    ser_triggers,
)
from enactr.flow._ser_specs import (
    ser_ai,
    ser_build,
    ser_dep,
    ser_helm,
    ser_kustomize,
    ser_matrix,
    ser_retry,
    ser_soft_fail,
    ser_storage_ref,
    ser_terraform,
)
from enactr.flow.actions import (
    Action,
    AiAction,
    BlockAction,
    BuildAction,
    CommandAction,
    CommonAction,
    GroupAction,
    HelmAction,
    InputAction,
    KustomizeAction,
    TaskAction,
    TerraformAction,
    TriggerAction,
    WaitAction,
)
from enactr.flow.config import (
    CheckoutConfig,
    InputSpec,
    MetadataImport,
    NotifyRule,
    Permissions,
    ResourceSpec,
    StorageConfig,
    Triggers,
)
from enactr.flow.validate import validate_flow


class _NoAliasSafeDumper(yaml.SafeDumper):
    """YAML SafeDumper that never emits anchors or aliases."""

    def ignore_aliases(self, data: Any) -> bool:
        return True


def _populate_common(action: CommonAction, out: dict[str, Any]) -> None:
    put_if(out, "key", action.key)
    put_if(out, "label", action.label)
    put_if(out, "if", action.if_)
    if action.depends_on:
        out["depends_on"] = [ser_dep(d) for d in action.depends_on]
    put_if(out, "branches", action.branches)
    put_if(out, "skip", action.skip)
    if action.allow_dependency_failure:
        out["allow_dependency_failure"] = True
    if action.notify:
        out["notify"] = [ser_notify_rule(n) for n in action.notify]


def _populate_task(action: TaskAction, out: dict[str, Any]) -> None:
    if action.agents:
        out["agents"] = dict(action.agents)
    if action.env:
        out["env"] = dict(action.env)
    put_if(out, "resources", action.resources)
    put_if(out, "timeout", action.timeout)
    put_if(out, "priority", action.priority)
    if action.matrix is not None:
        out["matrix"] = ser_matrix(action.matrix)
    if action.retry is not None:
        retry_dict = ser_retry(action.retry)
        if retry_dict:
            out["retry"] = retry_dict
    if action.soft_fail is not None:
        out["soft_fail"] = ser_soft_fail(action.soft_fail)
    put_if(out, "concurrency", action.concurrency)
    put_if(out, "concurrency_group", action.concurrency_group)
    if action.secrets:
        out["secrets"] = dict(action.secrets)
    if action.variables:
        out["variables"] = dict(action.variables)
    if action.checkout is not None:
        out["checkout"] = ser_checkout(action.checkout)
    if action.permissions is not None:
        out["permissions"] = (
            dict(action.permissions) if isinstance(action.permissions, dict) else action.permissions
        )
    if action.pull:
        out["pull"] = [ser_storage_ref(r) for r in action.pull]


def action_to_dict(action: Action) -> dict[str, Any]:
    """Convert any of the 11 Action dataclasses into a canonical schema-compliant dict."""
    out: dict[str, Any] = {}
    _populate_common(action, out)

    if isinstance(action, CommandAction):
        _populate_task(action, out)
        put_if(out, "uses", action.uses)
        put_if(out, "remote", action.remote)
        put_if(out, "parallelism", action.parallelism)
        if action.args:
            out["args"] = dict(action.args)
        if action.push:
            out["push"] = [ser_storage_ref(r) for r in action.push]
        out["command"] = list(action.command) if isinstance(action.command, list) else action.command
    elif isinstance(action, BuildAction):
        _populate_task(action, out)
        out["build"] = ser_build(action.build)
    elif isinstance(action, HelmAction):
        _populate_task(action, out)
        out["helm"] = ser_helm(action.helm)
    elif isinstance(action, TerraformAction):
        _populate_task(action, out)
        out["terraform"] = ser_terraform(action.terraform)
    elif isinstance(action, KustomizeAction):
        _populate_task(action, out)
        out["kustomize"] = ser_kustomize(action.kustomize)
    elif isinstance(action, AiAction):
        _populate_task(action, out)
        out["ai"] = ser_ai(action.ai)
    elif isinstance(action, GroupAction):
        out["group"] = action.group
        if action.agents:
            out["agents"] = dict(action.agents)
        if action.matrix is not None:
            out["matrix"] = ser_matrix(action.matrix)
        out["actions"] = [action_to_dict(child) for child in action.actions]
    elif isinstance(action, WaitAction):
        out["wait"] = action.wait
        put_if(out, "continue_on_failure", action.continue_on_failure)
    elif isinstance(action, BlockAction):
        out["block"] = action.block
        put_if(out, "prompt", action.prompt)
        if action.matrix is not None:
            out["matrix"] = ser_matrix(action.matrix)
    elif isinstance(action, InputAction):
        out["input"] = action.input
        put_if(out, "prompt", action.prompt)
        if action.fields:
            out["fields"] = {k: ser_input_spec(v) for k, v in action.fields.items()}
        if action.matrix is not None:
            out["matrix"] = ser_matrix(action.matrix)
    elif isinstance(action, TriggerAction):
        out["trigger"] = action.trigger
        out["async"] = action.async_
        if action.run is not None:
            run_d: dict[str, Any] = {}
            put_if(run_d, "branch", action.run.branch)
            put_if(run_d, "commit", action.run.commit)
            put_if(run_d, "message", action.run.message)
            if action.run.env:
                run_d["env"] = dict(action.run.env)
            if action.run.meta_data:
                run_d["meta_data"] = dict(action.run.meta_data)
            if run_d:
                out["run"] = run_d
        if action.soft_fail is not None:
            out["soft_fail"] = ser_soft_fail(action.soft_fail)
        if action.matrix is not None:
            out["matrix"] = ser_matrix(action.matrix)
    else:
        raise TypeError(f"Unsupported action type: {type(action).__name__}")
    return out


def dump_yaml(data: dict[str, Any]) -> str:
    """Serialize data to canonical anchor-free YAML."""
    return yaml.dump(
        data,
        Dumper=_NoAliasSafeDumper,
        sort_keys=False,
        allow_unicode=True,
        default_flow_style=False,
    )


def actions_to_dict(actions: Sequence[Action]) -> dict[str, Any]:
    """Emit strictly `{'actions': [...]}` for dynamic UploadActions splicing."""
    return {"actions": [action_to_dict(a) for a in actions]}


def actions_to_yaml(actions: Sequence[Action]) -> str:
    """Emit canonical `actions:` YAML for dynamic runtime splicing."""
    return dump_yaml(actions_to_dict(actions))


@dataclass
class Flow:
    """Zero-network, forward-only typed Enactr Flow definition."""

    name: str | None = None
    on: Triggers | None = None
    inputs: dict[str, InputSpec] = field(default_factory=dict)
    uses: str | None = None
    env: dict[str, str] = field(default_factory=dict)
    agents: dict[str, str] = field(default_factory=dict)
    secrets: dict[str, str] = field(default_factory=dict)
    variables: dict[str, str] = field(default_factory=dict)
    storage: StorageConfig | None = None
    cache: bool | None = None
    resources: dict[str, ResourceSpec] = field(default_factory=dict)
    metadata: dict[str, MetadataImport] = field(default_factory=dict)
    concurrency: int | None = None
    notify: list[NotifyRule] = field(default_factory=list)
    checkout: CheckoutConfig | None = None
    permissions: Permissions | None = None
    actions: list[Action] = field(default_factory=list)

    def add(self, *actions: Action) -> Flow:
        """Append one or more actions and return self for chaining."""
        self.actions.extend(actions)
        return self

    def validate(self) -> None:
        """Run offline structural validation in O(V + E)."""
        validate_flow(self)

    def to_dict(self) -> dict[str, Any]:
        """Serialize to a canonical dict matching schemas/flow.v1.schema.json."""
        out: dict[str, Any] = {}
        put_if(out, "name", self.name)
        if self.on is not None:
            on_dict = ser_triggers(self.on)
            if on_dict:
                out["on"] = on_dict
        if self.inputs:
            out["inputs"] = {k: ser_input_spec(v) for k, v in self.inputs.items()}
        put_if(out, "uses", self.uses)
        if self.env:
            out["env"] = dict(self.env)
        if self.agents:
            out["agents"] = dict(self.agents)
        if self.secrets:
            out["secrets"] = dict(self.secrets)
        if self.variables:
            out["variables"] = dict(self.variables)
        if self.storage is not None:
            st_dict = ser_storage(self.storage)
            if st_dict:
                out["storage"] = st_dict
        put_if(out, "cache", self.cache)
        if self.resources:
            out["resources"] = {k: ser_resource_spec(v) for k, v in self.resources.items()}
        if self.metadata:
            out["metadata"] = {k: ser_metadata_import(v) for k, v in self.metadata.items()}
        put_if(out, "concurrency", self.concurrency)
        if self.notify:
            out["notify"] = [ser_notify_rule(n) for n in self.notify]
        if self.checkout is not None:
            co_dict = ser_checkout(self.checkout)
            if co_dict:
                out["checkout"] = co_dict
        if self.permissions is not None:
            out["permissions"] = (
                dict(self.permissions) if isinstance(self.permissions, dict) else self.permissions
            )
        out["actions"] = [action_to_dict(a) for a in self.actions]
        return out

    def to_yaml(self) -> str:
        """Serialize Flow to canonical anchor-free YAML."""
        return dump_yaml(self.to_dict())

    def to_json(self) -> str:
        """Serialize Flow to canonical JSON."""
        return json.dumps(self.to_dict(), indent=2)

    def write_yaml(self, path: str | Path) -> None:
        """Write canonical YAML to path."""
        Path(path).write_text(self.to_yaml(), encoding="utf-8")
