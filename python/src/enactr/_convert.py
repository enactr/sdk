"""Internal converters from generated protobuf messages to typed SDK domain dataclasses."""

from __future__ import annotations

from datetime import datetime, timedelta, timezone
from enum import IntEnum
from typing import TypeVar

from google.protobuf.duration_pb2 import Duration as ProtoDuration
from google.protobuf.timestamp_pb2 import Timestamp as ProtoTimestamp

from enactr.proto.enactr.runtime.v1 import action_context_pb2
from enactr.proto.enactr.v1 import common_pb2, flow_pb2, metadata_pb2, run_pb2, secret_pb2, variable_pb2
from enactr.types import (
    ActionGraph,
    ActionGraphEntry,
    ActionGraphEntryKind,
    ActionGraphFanoutKind,
    Annotation,
    DispatchInput,
    FlowHealth,
    FlowInfo,
    Metadata,
    Resources,
    Run,
    RunAction,
    RunSnapshot,
    UploadActionsResult,
    WorkspaceSecret,
    WorkspaceSecretEvent,
    WorkspaceVariable,
)


_EPOCH = datetime(1970, 1, 1, tzinfo=timezone.utc)
_EnumT = TypeVar("_EnumT", bound=IntEnum)


def _safe_enum(enum_cls: type[_EnumT], value: int, default: _EnumT) -> _EnumT:
    try:
        return enum_cls(value)
    except ValueError:
        return default


def _ts_to_dt(ts: ProtoTimestamp, has_field: bool) -> datetime | None:
    if not has_field:
        return None
    return _EPOCH + timedelta(seconds=ts.seconds, microseconds=ts.nanos // 1000)


def _dur_to_td(dur: ProtoDuration, has_field: bool) -> timedelta | None:
    if not has_field:
        return None
    return timedelta(seconds=dur.seconds, microseconds=dur.nanos // 1000)


def resources_from_proto(msg: common_pb2.Resources, has_field: bool) -> Resources | None:
    if not has_field:
        return None
    return Resources(cpu=msg.cpu, memory=msg.memory)


def flow_from_proto(msg: flow_pb2.Flow) -> FlowInfo:
    return FlowInfo(
        id=msg.id,
        workspace_id=msg.workspace_id,
        flow_ref=msg.flow_ref,
        source=msg.source,
        owner=msg.owner,
        repo=msg.repo,
        path=msg.path,
        file=msg.file,
        display_name=msg.display_name,
        state=msg.state,
        on_default_branch=msg.on_default_branch,
        concurrency=msg.concurrency,
        health=_safe_enum(FlowHealth, msg.health, FlowHealth.UNSPECIFIED),
        last_run_number=msg.last_run_number,
        last_run_at=_ts_to_dt(msg.last_run_at, msg.HasField("last_run_at")),
        scheduled=msg.scheduled,
        next_scheduled_at=_ts_to_dt(msg.next_scheduled_at, msg.HasField("next_scheduled_at")),
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
        updated_at=_ts_to_dt(msg.updated_at, msg.HasField("updated_at")),
    )


def dispatch_input_from_proto(msg: run_pb2.DispatchInput) -> DispatchInput:
    return DispatchInput(
        name=msg.name,
        type=msg.type,
        description=msg.description,
        required=msg.required,
        default=msg.default,
        options=list(msg.options),
    )


def run_from_proto(msg: run_pb2.Run) -> Run:
    return Run(
        id=msg.id,
        flow_id=msg.flow_id,
        number=msg.number,
        attempt=msg.attempt,
        state=msg.state,
        is_terminal=msg.is_terminal,
        event_name=msg.event_name,
        event_action=msg.event_action,
        ref=msg.ref,
        ref_name=msg.ref_name,
        ref_type=msg.ref_type,
        sha=msg.sha,
        message=msg.message,
        definition_sha=msg.definition_sha,
        definition_blob_sha=msg.definition_blob_sha,
        head_ref=msg.head_ref,
        base_ref=msg.base_ref,
        head_sha=msg.head_sha,
        pull_request_number=msg.pull_request_number,
        head_repository=msg.head_repository,
        actor=msg.actor,
        triggering_actor=msg.triggering_actor,
        trusted=msg.trusted,
        inputs=dict(msg.inputs),
        trigger_id=msg.trigger_id,
        triggered_at=_ts_to_dt(msg.triggered_at, msg.HasField("triggered_at")),
        env=dict(msg.env),
        meta_data=dict(msg.meta_data),
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
        started_at=_ts_to_dt(msg.started_at, msg.HasField("started_at")),
        finished_at=_ts_to_dt(msg.finished_at, msg.HasField("finished_at")),
        actor_user_id=msg.actor_user_id,
        triggering_actor_user_id=msg.triggering_actor_user_id,
    )


def action_from_proto(msg: run_pb2.Action) -> RunAction:
    return RunAction(
        id=msg.id,
        run_id=msg.run_id,
        key=msg.key,
        label=msg.label,
        action_type=msg.action_type,
        state=msg.state,
        command=msg.command,
        image=msg.image,
        agent_query=dict(msg.agent_query),
        env=dict(msg.env),
        depends_on=list(msg.depends_on),
        parent_group_id=msg.parent_group_id,
        sort_order=msg.sort_order,
        exit_code=msg.exit_code,
        agent_id=msg.agent_id,
        retry_count=msg.retry_count,
        max_retries=msg.max_retries,
        parallelism=msg.parallelism,
        parallel_index=msg.parallel_index,
        priority=msg.priority,
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
        started_at=_ts_to_dt(msg.started_at, msg.HasField("started_at")),
        finished_at=_ts_to_dt(msg.finished_at, msg.HasField("finished_at")),
        is_terminal=msg.is_terminal,
        generated_by_action_id=msg.generated_by_action_id,
        timeout=_dur_to_td(msg.timeout, msg.HasField("timeout")),
        environment_variables=dict(msg.environment_variables),
        prompt=msg.prompt,
        input_fields=[dispatch_input_from_proto(i) for i in msg.input_fields],
        matrix_values=dict(msg.matrix_values),
        error_type=msg.error_type,
        error_reason=msg.error_reason,
        resources=resources_from_proto(msg.resources, msg.HasField("resources")),
    )


def annotation_from_proto(msg: run_pb2.Annotation) -> Annotation:
    return Annotation(
        id=msg.id,
        run_id=msg.run_id,
        action_id=msg.action_id,
        style=msg.style,
        body=msg.body,
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
    )


def run_snapshot_from_proto(msg: run_pb2.GetRunResponse) -> RunSnapshot:
    entries = [
        ActionGraphEntry(
            kind=_safe_enum(ActionGraphEntryKind, entry.kind, ActionGraphEntryKind.UNSPECIFIED),
            level=entry.level,
            action=action_from_proto(entry.action) if entry.HasField("action") else None,
            fanout_kind=_safe_enum(
                ActionGraphFanoutKind, entry.fanout_kind, ActionGraphFanoutKind.UNSPECIFIED
            ),
            aggregate_state=entry.aggregate_state,
            aggregate_started_at=_ts_to_dt(
                entry.aggregate_started_at, entry.HasField("aggregate_started_at")
            ),
            aggregate_finished_at=_ts_to_dt(
                entry.aggregate_finished_at, entry.HasField("aggregate_finished_at")
            ),
            count=entry.count,
            label=entry.label,
        )
        for entry in msg.graph.entries
    ]
    return RunSnapshot(
        run=run_from_proto(msg.run),
        graph=ActionGraph(entries=entries),
        commit_url=msg.commit_url,
        head_commit_url=msg.head_commit_url,
        pull_request_url=msg.pull_request_url,
        superseded_action_ids=dict(msg.superseded_action_ids),
        annotations=[annotation_from_proto(a) for a in msg.annotations],
    )


def metadata_from_proto(msg: metadata_pb2.Metadata) -> Metadata:
    return Metadata(
        flow_id=msg.flow_id,
        scope=msg.scope,
        key=msg.key,
        value=msg.value,
        run_id=msg.run_id,
        action_id=msg.action_id,
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
        updated_at=_ts_to_dt(msg.updated_at, msg.HasField("updated_at")),
    )


def secret_from_proto(msg: secret_pb2.WorkspaceSecret) -> WorkspaceSecret:
    return WorkspaceSecret(
        id=msg.id,
        name=msg.name,
        workspace_id=msg.workspace_id,
        created_by=msg.created_by,
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
        updated_at=_ts_to_dt(msg.updated_at, msg.HasField("updated_at")),
    )


def secret_event_from_proto(msg: secret_pb2.WorkspaceSecretEvent) -> WorkspaceSecretEvent:
    return WorkspaceSecretEvent(
        id=msg.id,
        event_type=msg.event_type,
        secret_names=list(msg.secret_names),
        actor_id=msg.actor_id,
        action_id=msg.action_id,
        run_id=msg.run_id,
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
        actor_display=msg.actor_display,
        flow_name=msg.flow_name,
        run_number=msg.run_number,
        action_label=msg.action_label,
    )


def variable_from_proto(msg: variable_pb2.WorkspaceVariable) -> WorkspaceVariable:
    return WorkspaceVariable(
        id=msg.id,
        name=msg.name,
        value=msg.value,
        workspace_id=msg.workspace_id,
        created_by=msg.created_by,
        created_at=_ts_to_dt(msg.created_at, msg.HasField("created_at")),
        updated_at=_ts_to_dt(msg.updated_at, msg.HasField("updated_at")),
    )


def upload_actions_from_proto(msg: action_context_pb2.UploadActionsResponse) -> UploadActionsResult:
    return UploadActionsResult(
        actions_created=msg.actions_created,
        inserted_actions=[action_from_proto(a) for a in msg.inserted_actions],
    )
