"""Action specification dataclasses for Enactr Flow authoring."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Literal

ExitStatusMatch = int | Literal["*"]
DeployMode = Literal["apply", "plan", "destroy"]


@dataclass
class DependencyRef:
    """Explicit dependency reference with optional allow_failure override."""

    action: str
    allow_failure: bool = False


@dataclass
class StorageRef:
    """Artifact pull/push specification referencing a declared storage backend."""

    store: str
    paths: list[str] = field(default_factory=list)
    exclude: list[str] = field(default_factory=list)
    from_: str | None = None
    to: str | None = None


@dataclass
class SoftFailEntry:
    """Exit-status matcher for action soft_fail lists."""

    exit_status: ExitStatusMatch


@dataclass
class AutoRetry:
    """Automatic retry rule matching exit status up to limit attempts."""

    limit: int | None = None
    exit_status: ExitStatusMatch | None = None


@dataclass
class RetryConfig:
    """Retry configuration for task actions."""

    automatic: list[AutoRetry] = field(default_factory=list)


@dataclass
class MatrixAdjustment:
    """Per-combination matrix adjustment."""

    with_: dict[str, Any]
    skip: bool | str | None = None
    soft_fail: bool | list[SoftFailEntry] | None = None


@dataclass
class MatrixConfig:
    """Matrix fan-out configuration."""

    setup: dict[str, list[Any]]
    adjustments: list[MatrixAdjustment] = field(default_factory=list)


@dataclass
class ApproveConfig:
    """Structured deploy approval configuration with custom prompt."""

    prompt: str | None = None


@dataclass
class RegistryAuth:
    """OCI/Docker registry credentials (values may reference enactr:// secrets)."""

    server: str | None = None
    username: str | None = None
    password: str | None = None


@dataclass
class KubernetesAuth:
    """Kubernetes cluster credentials referencing workspace secrets."""

    kubeconfig_secret: str | None = None
    context: str | None = None
    server: str | None = None
    token_secret: str | None = None
    ca_secret: str | None = None
    client_cert_secret: str | None = None
    client_key_secret: str | None = None


@dataclass
class BuildKitTls:
    """mTLS configuration for remote BuildKit daemons."""

    ca: str
    cert: str
    key: str
    servername: str | None = None


@dataclass
class BuildKitConfig:
    """Structured BuildKit endpoint configuration."""

    addr: str | None = None
    endpoints: dict[str, str] = field(default_factory=dict)
    tls: BuildKitTls | None = None


@dataclass
class BuildSpec:
    """OCI image build specification (`build:`)."""

    context: str | None = None
    dockerfile: str | None = None
    target: str | None = None
    platforms: list[str] = field(default_factory=list)
    tags: list[str] = field(default_factory=list)
    args: dict[str, str] = field(default_factory=dict)
    secrets: list[str] = field(default_factory=list)
    registry: RegistryAuth | None = None
    cache: Literal["registry", "local", "none"] | None = None
    push: bool | None = None
    provenance: Literal["none", "min", "max"] | None = None
    sbom: bool | None = None
    buildkit: str | BuildKitConfig | None = None


@dataclass
class HelmRepoAuth:
    """HTTP credentials for a private Helm chart repository."""

    username: str
    password: str


@dataclass
class HelmSpec:
    """Helm deployment specification (`helm:`)."""

    release: str
    chart: str
    mode: DeployMode | None = None
    approve: bool | ApproveConfig | None = None
    annotate: bool | None = None
    image: str | None = None
    repo: str | None = None
    repo_auth: HelmRepoAuth | None = None
    registry: RegistryAuth | None = None
    version: str | None = None
    namespace: str | None = None
    create_namespace: bool | None = None
    values: list[str] = field(default_factory=list)
    set: dict[str, str] = field(default_factory=dict)
    set_string: dict[str, str] = field(default_factory=dict)
    atomic: bool | None = None
    wait: bool | None = None
    timeout: str | None = None
    history_max: int | None = None
    dependency_update: bool | None = None
    test: bool | None = None
    kubernetes: KubernetesAuth | None = None


@dataclass
class TerraformSpec:
    """Terraform / OpenTofu deployment specification (`terraform:`)."""

    engine: Literal["terraform", "opentofu"] | None = None
    mode: DeployMode | None = None
    approve: bool | ApproveConfig | None = None
    annotate: bool | None = None
    image: str | None = None
    dir: str | None = None
    version: str | None = None
    workspace: str | None = None
    var_files: list[str] = field(default_factory=list)
    vars: dict[str, str] = field(default_factory=dict)
    backend_config: dict[str, str] = field(default_factory=dict)
    cli_config_secret: str | None = None
    targets: list[str] = field(default_factory=list)
    parallelism: int | None = None
    refresh: bool | None = None
    lock_timeout: str | None = None
    save_plan: bool | None = None
    plan_store: str | None = None
    plugin_cache: bool | None = None
    outputs: list[str] = field(default_factory=list)


@dataclass
class KustomizeImage:
    """Image override entry inside `kustomize.images`."""

    name: str
    new_name: str | None = None
    new_tag: str | None = None
    digest: str | None = None


@dataclass
class KustomizeSpec:
    """Kustomize deployment specification (`kustomize:`)."""

    mode: DeployMode | None = None
    approve: bool | ApproveConfig | None = None
    annotate: bool | None = None
    image: str | None = None
    path: str | None = None
    namespace: str | None = None
    images: list[KustomizeImage] = field(default_factory=list)
    server_side: bool | None = None
    force_conflicts: bool | None = None
    field_manager: str | None = None
    prune: str | None = None
    enable_helm: bool | None = None
    wait_for: list[str] = field(default_factory=list)
    timeout: str | None = None
    kubernetes: KubernetesAuth | None = None


@dataclass
class FromMetadata:
    """Reference to a run metadata key inside `ai.context`."""

    from_metadata: str


@dataclass
class AiSpec:
    """Sandboxed AI verification/agent specification (`ai:`)."""

    model: str
    provider: str | None = None
    base_url: str | None = None
    api_key: str | None = None
    mode: Literal["read", "mutate"] | None = None
    output: Literal["text", "verdict"] | None = None
    prompt: str | None = None
    prompt_file: str | None = None
    context: dict[str, str | FromMetadata] = field(default_factory=dict)
    namespaces: list[str] = field(default_factory=list)
    temperature: float | None = None
    max_tokens: int | None = None
    max_turns: int | None = None
    reasoning_effort: str | None = None
    tool_timeout: str | None = None
    max_tool_output_bytes: int | None = None
    max_wait: str | None = None
    annotate: bool | None = None
    image: str | None = None
    kubernetes: KubernetesAuth | None = None


@dataclass
class TriggerRunConfig:
    """Run options for a `TriggerAction` (`run:`)."""

    branch: str | None = None
    commit: str | None = None
    message: str | None = None
    env: dict[str, str] = field(default_factory=dict)
    meta_data: dict[str, str] = field(default_factory=dict)
