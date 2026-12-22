"""Top-level Enactr Flow configuration dataclasses (zero-network, forward-only)."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Literal

StringOrList = str | list[str]
PermissionLevel = Literal["read", "write", "none"]
Permissions = Literal["read-all", "write-all"] | dict[str, PermissionLevel]


@dataclass
class TriggerEvent:
    """Generic trigger filter block for Git/repository/workflow events."""

    types: StringOrList | None = None
    branches: StringOrList | None = None
    branches_ignore: StringOrList | None = None
    tags: StringOrList | None = None
    tags_ignore: StringOrList | None = None
    paths: StringOrList | None = None
    paths_ignore: StringOrList | None = None
    workflows: StringOrList | None = None


@dataclass
class PushTrigger:
    """Filter configuration for `on.push`."""

    branches: StringOrList | None = None
    branches_ignore: StringOrList | None = None
    tags: StringOrList | None = None
    tags_ignore: StringOrList | None = None
    paths: StringOrList | None = None
    paths_ignore: StringOrList | None = None


@dataclass
class PullRequestTrigger:
    """Filter configuration for `on.pull_request` / `on.pull_request_target`."""

    types: StringOrList | None = None
    branches: StringOrList | None = None
    branches_ignore: StringOrList | None = None
    paths: StringOrList | None = None
    paths_ignore: StringOrList | None = None


@dataclass
class ScheduleTrigger:
    """5-field cron schedule entry under `on.schedule`."""

    cron: str
    timezone: str = "UTC"


@dataclass
class Triggers:
    """Top-level `on:` trigger configuration."""

    push: PushTrigger | TriggerEvent | None = None
    pull_request: PullRequestTrigger | TriggerEvent | None = None
    pull_request_target: PullRequestTrigger | TriggerEvent | None = None
    schedule: list[ScheduleTrigger] = field(default_factory=list)
    release: TriggerEvent | None = None
    merge_group: TriggerEvent | None = None
    repository_dispatch: TriggerEvent | None = None
    workflow_run: TriggerEvent | None = None


@dataclass
class InputSpec:
    """Typed dispatch or blocking-input field specification."""

    type: Literal["string", "boolean", "number", "choice"] = "string"
    description: str = ""
    required: bool = False
    default: str | int | float | bool | None = None
    options: list[str] = field(default_factory=list)


@dataclass
class ResourceSpec:
    """Named Kubernetes Guaranteed-QoS compute profile."""

    cpu: str | None = None
    memory: str | None = None


@dataclass
class StorageAuth:
    """Environment-variable auth references for HTTP storage backends."""

    username_env: str | None = None
    password_env: str | None = None
    token_env: str | None = None


@dataclass
class S3Backend:
    """S3-compatible artifact storage backend."""

    name: str
    bucket: str
    region: str | None = None
    endpoint: str | None = None
    path: str | None = None
    create_bucket: bool | None = None
    scope: Literal["run", "global"] = "run"


@dataclass
class HttpBackend:
    """HTTP artifact storage backend."""

    name: str
    url: str
    auth: StorageAuth | None = None
    scope: Literal["run", "global"] = "run"


@dataclass
class LocalBackend:
    """Local filesystem artifact storage backend."""

    name: str
    path: str
    scope: Literal["run", "global"] = "run"


@dataclass
class StorageConfig:
    """Flow-level artifact storage backend declarations."""

    s3: list[S3Backend] = field(default_factory=list)
    http: list[HttpBackend] = field(default_factory=list)
    local: list[LocalBackend] = field(default_factory=list)


@dataclass
class MetadataImport:
    """Read-only flow metadata import binding."""

    flow: str
    scope: str | None = None
    keys: list[str] = field(default_factory=list)


@dataclass
class SlackRuleOptions:
    """Per-rule Slack destination and threading overrides."""

    channel: str | None = None
    thread: bool | None = None


@dataclass
class PagerDutyRuleOptions:
    """Per-rule PagerDuty routing and severity options."""

    severity: Literal["critical", "error", "warning", "info"] | None = None
    component: str | None = None
    group: str | None = None
    class_: str | None = None
    dedup_key: str | None = None


@dataclass
class NotifyRule:
    """Notification rule attachable to a flow or individual action."""

    channel: str
    on: list[str] = field(default_factory=lambda: ["failed"])
    if_: str | None = None
    title: str | None = None
    message: str | None = None
    data: dict[str, str] = field(default_factory=dict)
    slack: SlackRuleOptions | None = None
    pagerduty: PagerDutyRuleOptions | None = None


@dataclass
class CheckoutConfig:
    """Git checkout behavior for a flow or individual task action."""

    skip: bool | None = None
    depth: int | None = None
    submodules: bool | Literal["recursive"] | None = None
    sparse: list[str] | None = None
    commit_verification: Literal["strict", "off"] | None = None
