"""Internal canonical dictionary serializers for Flow-level config models."""

from __future__ import annotations

from typing import Any

from enactr.flow.config import (
    CheckoutConfig,
    InputSpec,
    MetadataImport,
    NotifyRule,
    PullRequestTrigger,
    PushTrigger,
    ResourceSpec,
    ScheduleTrigger,
    StorageAuth,
    StorageConfig,
    TriggerEvent,
    Triggers,
)


def put_if(out: dict[str, Any], key: str, value: Any) -> None:
    if value is None:
        return
    if isinstance(value, (list, dict)) and not value:
        return
    out[key] = value


def ser_trigger_event(ev: PushTrigger | PullRequestTrigger | TriggerEvent) -> dict[str, Any]:
    out: dict[str, Any] = {}
    if hasattr(ev, "types"):
        put_if(out, "types", ev.types)
    put_if(out, "branches", ev.branches)
    put_if(out, "branches-ignore", ev.branches_ignore)
    if hasattr(ev, "tags"):
        put_if(out, "tags", ev.tags)
    if hasattr(ev, "tags_ignore"):
        put_if(out, "tags-ignore", ev.tags_ignore)
    put_if(out, "paths", ev.paths)
    put_if(out, "paths-ignore", ev.paths_ignore)
    if hasattr(ev, "workflows"):
        put_if(out, "workflows", ev.workflows)
    return out


def ser_schedule(s: ScheduleTrigger) -> dict[str, Any]:
    out: dict[str, Any] = {"cron": s.cron}
    if s.timezone:
        out["timezone"] = s.timezone
    return out


def ser_triggers(t: Triggers) -> dict[str, Any]:
    out: dict[str, Any] = {}
    if t.push is not None:
        out["push"] = ser_trigger_event(t.push)
    if t.pull_request is not None:
        out["pull_request"] = ser_trigger_event(t.pull_request)
    if t.pull_request_target is not None:
        out["pull_request_target"] = ser_trigger_event(t.pull_request_target)
    if t.schedule:
        out["schedule"] = [ser_schedule(s) for s in t.schedule]
    if t.release is not None:
        out["release"] = ser_trigger_event(t.release)
    if t.merge_group is not None:
        out["merge_group"] = ser_trigger_event(t.merge_group)
    if t.repository_dispatch is not None:
        out["repository_dispatch"] = ser_trigger_event(t.repository_dispatch)
    if t.workflow_run is not None:
        out["workflow_run"] = ser_trigger_event(t.workflow_run)
    return out


def ser_input_spec(spec: InputSpec) -> dict[str, Any]:
    out: dict[str, Any] = {"type": spec.type}
    if spec.description:
        out["description"] = spec.description
    if spec.required:
        out["required"] = True
    if spec.default is not None:
        out["default"] = spec.default
    if spec.options:
        out["options"] = list(spec.options)
    return out


def ser_resource_spec(spec: ResourceSpec) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "cpu", spec.cpu)
    put_if(out, "memory", spec.memory)
    return out


def ser_storage_auth(auth: StorageAuth) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "username_env", auth.username_env)
    put_if(out, "password_env", auth.password_env)
    put_if(out, "token_env", auth.token_env)
    return out


def ser_storage(cfg: StorageConfig) -> dict[str, Any]:
    out: dict[str, Any] = {}
    if cfg.s3:
        items = []
        for b in cfg.s3:
            d: dict[str, Any] = {"name": b.name, "bucket": b.bucket}
            put_if(d, "region", b.region)
            put_if(d, "endpoint", b.endpoint)
            put_if(d, "path", b.path)
            put_if(d, "create_bucket", b.create_bucket)
            put_if(d, "scope", b.scope)
            items.append(d)
        out["s3"] = items
    if cfg.http:
        items = []
        for b in cfg.http:
            d = {"name": b.name, "url": b.url}
            if b.auth is not None:
                d["auth"] = ser_storage_auth(b.auth)
            put_if(d, "scope", b.scope)
            items.append(d)
        out["http"] = items
    if cfg.local:
        items = []
        for b in cfg.local:
            d = {"name": b.name, "path": b.path}
            put_if(d, "scope", b.scope)
            items.append(d)
        out["local"] = items
    return out


def ser_metadata_import(imp: MetadataImport) -> dict[str, Any]:
    out: dict[str, Any] = {"flow": imp.flow}
    put_if(out, "scope", imp.scope)
    if imp.keys:
        out["keys"] = list(imp.keys)
    return out


def ser_notify_rule(rule: NotifyRule) -> dict[str, Any]:
    out: dict[str, Any] = {"channel": rule.channel}
    if rule.on:
        out["on"] = list(rule.on)
    put_if(out, "if", rule.if_)
    put_if(out, "title", rule.title)
    put_if(out, "message", rule.message)
    if rule.data:
        out["data"] = dict(rule.data)
    if rule.slack is not None:
        sl: dict[str, Any] = {}
        put_if(sl, "channel", rule.slack.channel)
        put_if(sl, "thread", rule.slack.thread)
        if sl:
            out["slack"] = sl
    if rule.pagerduty is not None:
        pd: dict[str, Any] = {}
        put_if(pd, "severity", rule.pagerduty.severity)
        put_if(pd, "component", rule.pagerduty.component)
        put_if(pd, "group", rule.pagerduty.group)
        put_if(pd, "class", rule.pagerduty.class_)
        put_if(pd, "dedup_key", rule.pagerduty.dedup_key)
        if pd:
            out["pagerduty"] = pd
    return out


def ser_checkout(cfg: CheckoutConfig) -> dict[str, Any]:
    out: dict[str, Any] = {}
    put_if(out, "skip", cfg.skip)
    put_if(out, "depth", cfg.depth)
    put_if(out, "submodules", cfg.submodules)
    if cfg.sparse is not None:
        out["sparse"] = list(cfg.sparse)
    put_if(out, "commit_verification", cfg.commit_verification)
    return out
