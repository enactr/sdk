"""All 11 typed Enactr Action dataclasses."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import TypeAlias

from enactr.flow.config import CheckoutConfig, InputSpec, NotifyRule, Permissions, StringOrList
from enactr.flow.specs import (
    AiSpec,
    BuildSpec,
    DependencyRef,
    HelmSpec,
    KustomizeSpec,
    MatrixConfig,
    RetryConfig,
    SoftFailEntry,
    StorageRef,
    TerraformSpec,
    TriggerRunConfig,
)


@dataclass(kw_only=True)
class CommonAction:
    """Fields shared across all 11 Enactr action types."""

    key: str | None = None
    label: str | None = None
    if_: str | None = None
    depends_on: list[str | DependencyRef] = field(default_factory=list)
    branches: StringOrList | None = None
    skip: bool | str | None = None
    allow_dependency_failure: bool = False
    notify: list[NotifyRule] = field(default_factory=list)


@dataclass(kw_only=True)
class TaskAction(CommonAction):
    """Fields shared by executable pod-based task actions."""

    agents: dict[str, str] = field(default_factory=dict)
    env: dict[str, str] = field(default_factory=dict)
    resources: str | None = None
    timeout: str | None = None
    priority: int | None = None
    matrix: MatrixConfig | None = None
    retry: RetryConfig | None = None
    soft_fail: bool | list[SoftFailEntry] | None = None
    concurrency: int | None = None
    concurrency_group: str | None = None
    secrets: dict[str, str] = field(default_factory=dict)
    variables: dict[str, str] = field(default_factory=dict)
    checkout: CheckoutConfig | None = None
    permissions: Permissions | None = None
    pull: list[str | StorageRef] = field(default_factory=list)


@dataclass(kw_only=True)
class CommandAction(TaskAction):
    """Shell or plugin command execution action (`command:`)."""

    command: StringOrList
    uses: str | None = None
    remote: str | None = None
    parallelism: int | None = None
    args: dict[str, str] = field(default_factory=dict)
    push: list[str | StorageRef] = field(default_factory=list)


@dataclass(kw_only=True)
class BuildAction(TaskAction):
    """Container image build action (`build:`)."""

    build: BuildSpec


@dataclass(kw_only=True)
class HelmAction(TaskAction):
    """Helm deployment action (`helm:`)."""

    helm: HelmSpec


@dataclass(kw_only=True)
class TerraformAction(TaskAction):
    """Terraform / OpenTofu infrastructure action (`terraform:`)."""

    terraform: TerraformSpec


@dataclass(kw_only=True)
class KustomizeAction(TaskAction):
    """Kustomize deployment action (`kustomize:`)."""

    kustomize: KustomizeSpec


@dataclass(kw_only=True)
class AiAction(TaskAction):
    """Kernel-sandboxed AI verification/agent action (`ai:`)."""

    ai: AiSpec


@dataclass(kw_only=True)
class GroupAction(CommonAction):
    """Logical group of nested actions (`group:` + `actions:`)."""

    group: str
    actions: list[Action]
    agents: dict[str, str] = field(default_factory=dict)
    matrix: MatrixConfig | None = None


@dataclass(kw_only=True)
class WaitAction(CommonAction):
    """Explicit convergence barrier (`wait:`)."""

    wait: str | None = None
    continue_on_failure: bool | None = None


@dataclass(kw_only=True)
class BlockAction(CommonAction):
    """Manual approval gate (`block:`)."""

    block: str
    prompt: str | None = None
    matrix: MatrixConfig | None = None


@dataclass(kw_only=True)
class InputAction(CommonAction):
    """Manual approval gate collecting typed fields (`input:`)."""

    input: str
    prompt: str | None = None
    fields: dict[str, InputSpec] = field(default_factory=dict)
    matrix: MatrixConfig | None = None


@dataclass(kw_only=True)
class TriggerAction(CommonAction):
    """Downstream flow dispatch action (`trigger:`)."""

    trigger: str
    async_: bool = True
    run: TriggerRunConfig | None = None
    soft_fail: bool | list[SoftFailEntry] | None = None
    matrix: MatrixConfig | None = None


Action: TypeAlias = (
    CommandAction
    | BuildAction
    | HelmAction
    | TerraformAction
    | KustomizeAction
    | AiAction
    | GroupAction
    | WaitAction
    | BlockAction
    | InputAction
    | TriggerAction
)
