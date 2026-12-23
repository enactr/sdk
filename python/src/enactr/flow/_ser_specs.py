"""Internal canonical dictionary serializers for action spec models."""

from __future__ import annotations

from typing import Any

from enactr.flow._ser_config import put_if
from enactr.flow.specs import (
    AiSpec,
    ApproveConfig,
    BuildKitConfig,
    BuildSpec,
    DependencyRef,
    FromMetadata,
    HelmSpec,
    KubernetesAuth,
    KustomizeSpec,
    MatrixConfig,
    RegistryAuth,
    RetryConfig,
    SoftFailEntry,
    StorageRef,
    TerraformSpec,
)


def ser_dep(dep: str | DependencyRef) -> str | dict[str, Any]:
    if isinstance(dep, str):
        return dep
    out: dict[str, Any] = {"action": dep.action}
    if dep.allow_failure:
        out["allow_failure"] = True
    return out


def ser_storage_ref(ref: str | StorageRef) -> str | dict[str, Any]:
    if isinstance(ref, str):
        return ref
    out: dict[str, Any] = {"store": ref.store}
    if ref.paths:
        out["paths"] = list(ref.paths)
    if ref.exclude:
        out["exclude"] = list(ref.exclude)
    put_if(out, "from", ref.from_)
    put_if(out, "to", ref.to)
    return out


def ser_soft_fail(sf: bool | list[SoftFailEntry]) -> bool | list[dict[str, Any]]:
    if isinstance(sf, bool):
        return sf
    return [{"exit_status": entry.exit_status} for entry in sf]


def ser_retry(retry: RetryConfig) -> dict[str, Any]:
    items = []
    for auto in retry.automatic:
        d: dict[str, Any] = {}
        put_if(d, "limit", auto.limit)
        put_if(d, "exit_status", auto.exit_status)
        items.append(d)
    return {"automatic": items} if items else {}


def ser_matrix(matrix: MatrixConfig) -> dict[str, Any]:
    out: dict[str, Any] = {"setup": {k: list(v) for k, v in matrix.setup.items()}}
    if matrix.adjustments:
        adjs = []
        for adj in matrix.adjustments:
            d: dict[str, Any] = {"with": dict(adj.with_)}
            put_if(d, "skip", adj.skip)
            if adj.soft_fail is not None:
                d["soft_fail"] = ser_soft_fail(adj.soft_fail)
            adjs.append(d)
        out["adjustments"] = adjs
    return out


def ser_approve(approve: bool | ApproveConfig) -> bool | dict[str, Any]:
    if isinstance(approve, bool):
        return approve
    out: dict[str, Any] = {}
    put_if(out, "prompt", approve.prompt)
    return out


def ser_registry(reg: RegistryAuth) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "server", reg.server)
    put_if(out, "username", reg.username)
    put_if(out, "password", reg.password)
    return out


def ser_k8s(k8s: KubernetesAuth) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "kubeconfig_secret", k8s.kubeconfig_secret)
    put_if(out, "context", k8s.context)
    put_if(out, "server", k8s.server)
    put_if(out, "token_secret", k8s.token_secret)
    put_if(out, "ca_secret", k8s.ca_secret)
    put_if(out, "client_cert_secret", k8s.client_cert_secret)
    put_if(out, "client_key_secret", k8s.client_key_secret)
    return out


def ser_buildkit(bk: str | BuildKitConfig) -> str | dict[str, Any]:
    if isinstance(bk, str):
        return bk
    out: dict[str, Any] = {}
    put_if(out, "addr", bk.addr)
    if bk.endpoints:
        out["endpoints"] = dict(bk.endpoints)
    if bk.tls is not None:
        tls: dict[str, Any] = {"ca": bk.tls.ca, "cert": bk.tls.cert, "key": bk.tls.key}
        put_if(tls, "servername", bk.tls.servername)
        out["tls"] = tls
    return out


def ser_build(spec: BuildSpec) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "context", spec.context)
    put_if(out, "dockerfile", spec.dockerfile)
    put_if(out, "target", spec.target)
    if spec.platforms:
        out["platforms"] = list(spec.platforms)
    if spec.tags:
        out["tags"] = list(spec.tags)
    if spec.args:
        out["args"] = dict(spec.args)
    if spec.secrets:
        out["secrets"] = list(spec.secrets)
    if spec.registry is not None:
        out["registry"] = ser_registry(spec.registry)
    put_if(out, "cache", spec.cache)
    put_if(out, "push", spec.push)
    put_if(out, "provenance", spec.provenance)
    put_if(out, "sbom", spec.sbom)
    if spec.buildkit is not None:
        out["buildkit"] = ser_buildkit(spec.buildkit)
    return out


def ser_helm(spec: HelmSpec) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "mode", spec.mode)
    if spec.approve is not None:
        out["approve"] = ser_approve(spec.approve)
    put_if(out, "annotate", spec.annotate)
    put_if(out, "image", spec.image)
    out["release"] = spec.release
    out["chart"] = spec.chart
    put_if(out, "repo", spec.repo)
    if spec.repo_auth is not None:
        out["repo_auth"] = {"username": spec.repo_auth.username, "password": spec.repo_auth.password}
    if spec.registry is not None:
        out["registry"] = ser_registry(spec.registry)
    put_if(out, "version", spec.version)
    put_if(out, "namespace", spec.namespace)
    put_if(out, "create_namespace", spec.create_namespace)
    if spec.values:
        out["values"] = list(spec.values)
    if spec.set:
        out["set"] = dict(spec.set)
    if spec.set_string:
        out["set_string"] = dict(spec.set_string)
    put_if(out, "atomic", spec.atomic)
    put_if(out, "wait", spec.wait)
    put_if(out, "timeout", spec.timeout)
    put_if(out, "history_max", spec.history_max)
    put_if(out, "dependency_update", spec.dependency_update)
    put_if(out, "test", spec.test)
    if spec.kubernetes is not None:
        out["kubernetes"] = ser_k8s(spec.kubernetes)
    return out


def ser_terraform(spec: TerraformSpec) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "engine", spec.engine)
    put_if(out, "mode", spec.mode)
    if spec.approve is not None:
        out["approve"] = ser_approve(spec.approve)
    put_if(out, "annotate", spec.annotate)
    put_if(out, "image", spec.image)
    put_if(out, "dir", spec.dir)
    put_if(out, "version", spec.version)
    put_if(out, "workspace", spec.workspace)
    if spec.var_files:
        out["var_files"] = list(spec.var_files)
    if spec.vars:
        out["vars"] = dict(spec.vars)
    if spec.backend_config:
        out["backend_config"] = dict(spec.backend_config)
    put_if(out, "cli_config_secret", spec.cli_config_secret)
    if spec.targets:
        out["targets"] = list(spec.targets)
    put_if(out, "parallelism", spec.parallelism)
    put_if(out, "refresh", spec.refresh)
    put_if(out, "lock_timeout", spec.lock_timeout)
    put_if(out, "save_plan", spec.save_plan)
    put_if(out, "plan_store", spec.plan_store)
    put_if(out, "plugin_cache", spec.plugin_cache)
    if spec.outputs:
        out["outputs"] = list(spec.outputs)
    return out


def ser_kustomize(spec: KustomizeSpec) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "mode", spec.mode)
    if spec.approve is not None:
        out["approve"] = ser_approve(spec.approve)
    put_if(out, "annotate", spec.annotate)
    put_if(out, "image", spec.image)
    put_if(out, "path", spec.path)
    put_if(out, "namespace", spec.namespace)
    if spec.images:
        imgs = []
        for img in spec.images:
            d: dict[str, Any] = {"name": img.name}
            put_if(d, "new_name", img.new_name)
            put_if(d, "new_tag", img.new_tag)
            put_if(d, "digest", img.digest)
            imgs.append(d)
        out["images"] = imgs
    put_if(out, "server_side", spec.server_side)
    put_if(out, "force_conflicts", spec.force_conflicts)
    put_if(out, "field_manager", spec.field_manager)
    put_if(out, "prune", spec.prune)
    put_if(out, "enable_helm", spec.enable_helm)
    if spec.wait_for:
        out["wait_for"] = list(spec.wait_for)
    put_if(out, "timeout", spec.timeout)
    if spec.kubernetes is not None:
        out["kubernetes"] = ser_k8s(spec.kubernetes)
    return out


def ser_ai(spec: AiSpec) -> dict[str, Any]:
    out: dict[str, Any] = {"model": spec.model}
    put_if(out, "provider", spec.provider)
    put_if(out, "base_url", spec.base_url)
    put_if(out, "api_key", spec.api_key)
    put_if(out, "mode", spec.mode)
    put_if(out, "output", spec.output)
    put_if(out, "prompt", spec.prompt)
    put_if(out, "prompt_file", spec.prompt_file)
    if spec.context:
        out["context"] = {
            k: ({"from_metadata": v.from_metadata} if isinstance(v, FromMetadata) else v)
            for k, v in spec.context.items()
        }
    if spec.namespaces:
        out["namespaces"] = list(spec.namespaces)
    put_if(out, "temperature", spec.temperature)
    put_if(out, "max_tokens", spec.max_tokens)
    put_if(out, "max_turns", spec.max_turns)
    put_if(out, "reasoning_effort", spec.reasoning_effort)
    put_if(out, "tool_timeout", spec.tool_timeout)
    put_if(out, "max_tool_output_bytes", spec.max_tool_output_bytes)
    put_if(out, "max_wait", spec.max_wait)
    put_if(out, "annotate", spec.annotate)
    put_if(out, "image", spec.image)
    if spec.kubernetes is not None:
        out["kubernetes"] = ser_k8s(spec.kubernetes)
    return out
