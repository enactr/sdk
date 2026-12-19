import { timestampDate, type Duration, type Timestamp } from "@bufbuild/protobuf/wkt";
import type { Flow as ProtoFlow } from "./generated/enactr/v1/flow_pb.js";
import type { Metadata as ProtoMetadata } from "./generated/enactr/v1/metadata_pb.js";
import type {
  Action as ProtoAction,
  ActionGraph as ProtoActionGraph,
  ActionGraphEntry as ProtoActionGraphEntry,
  Annotation as ProtoAnnotation,
  DispatchInput as ProtoDispatchInput,
  GetDispatchInputsResponse,
  GetRunResponse,
  Run as ProtoRun,
} from "./generated/enactr/v1/run_pb.js";
import type {
  WorkspaceSecret as ProtoWorkspaceSecret,
  WorkspaceSecretEvent as ProtoWorkspaceSecretEvent,
} from "./generated/enactr/v1/secret_pb.js";
import type { WorkspaceVariable as ProtoWorkspaceVariable } from "./generated/enactr/v1/variable_pb.js";
import type {
  ActionGraph,
  ActionGraphEntry,
  Annotation,
  DispatchInput,
  DispatchInputs,
  FlowInfo,
  Metadata,
  Run,
  RunAction,
  RunSnapshot,
  WorkspaceSecret,
  WorkspaceSecretEvent,
  WorkspaceVariable,
} from "./types.js";

export function optTimestampToDate(ts: Timestamp | undefined): Date | undefined {
  return ts ? timestampDate(ts) : undefined;
}

function durationToMs(d: Duration | undefined): number | undefined {
  if (!d) {
    return undefined;
  }
  return Number(d.seconds) * 1000 + Math.round(d.nanos / 1_000_000);
}

export function mapFlow(f: ProtoFlow): FlowInfo {
  return {
    id: f.id,
    createdAt: optTimestampToDate(f.createdAt),
    updatedAt: optTimestampToDate(f.updatedAt),
    workspaceId: f.workspaceId,
    concurrency: f.concurrency,
    health: f.health,
    lastRunAt: optTimestampToDate(f.lastRunAt),
    lastRunNumber: f.lastRunNumber,
    nextScheduledAt: optTimestampToDate(f.nextScheduledAt),
    scheduled: f.scheduled,
    source: f.source,
    owner: f.owner,
    repo: f.repo,
    path: f.path,
    file: f.file,
    displayName: f.displayName,
    onDefaultBranch: f.onDefaultBranch,
    state: f.state,
    flowRef: f.flowRef,
  };
}

export function mapDispatchInput(i: ProtoDispatchInput): DispatchInput {
  return {
    name: i.name,
    type: i.type,
    description: i.description,
    required: i.required,
    default: i.default,
    options: [...i.options],
  };
}

export function mapDispatchInputs(res: GetDispatchInputsResponse): DispatchInputs {
  return {
    ref: res.ref,
    refType: res.refType,
    sha: res.sha,
    inputs: res.inputs.map(mapDispatchInput),
  };
}

export function mapRun(r: ProtoRun): Run {
  return {
    id: r.id,
    flowId: r.flowId,
    number: r.number,
    attempt: r.attempt,
    state: r.state,
    isTerminal: r.isTerminal,
    eventName: r.eventName,
    eventAction: r.eventAction,
    ref: r.ref,
    refName: r.refName,
    refType: r.refType,
    sha: r.sha,
    message: r.message,
    definitionSha: r.definitionSha,
    definitionBlobSha: r.definitionBlobSha,
    headRef: r.headRef,
    baseRef: r.baseRef,
    headSha: r.headSha,
    pullRequestNumber: r.pullRequestNumber,
    headRepository: r.headRepository,
    actor: r.actor,
    triggeringActor: r.triggeringActor,
    trusted: r.trusted,
    inputs: { ...r.inputs },
    triggerId: r.triggerId,
    triggeredAt: optTimestampToDate(r.triggeredAt),
    env: { ...r.env },
    metaData: { ...r.metaData },
    createdAt: optTimestampToDate(r.createdAt),
    startedAt: optTimestampToDate(r.startedAt),
    finishedAt: optTimestampToDate(r.finishedAt),
    actorUserId: r.actorUserId,
    triggeringActorUserId: r.triggeringActorUserId,
  };
}

export function mapRunAction(a: ProtoAction): RunAction {
  return {
    id: a.id,
    runId: a.runId,
    key: a.key,
    label: a.label,
    actionType: a.actionType,
    state: a.state,
    command: a.command,
    image: a.image,
    agentQuery: { ...a.agentQuery },
    env: { ...a.env },
    dependsOn: [...a.dependsOn],
    parentGroupId: a.parentGroupId,
    sortOrder: a.sortOrder,
    exitCode: a.exitCode,
    agentId: a.agentId,
    retryCount: a.retryCount,
    maxRetries: a.maxRetries,
    parallelism: a.parallelism,
    parallelIndex: a.parallelIndex,
    priority: a.priority,
    createdAt: optTimestampToDate(a.createdAt),
    startedAt: optTimestampToDate(a.startedAt),
    finishedAt: optTimestampToDate(a.finishedAt),
    isTerminal: a.isTerminal,
    generatedByActionId: a.generatedByActionId,
    timeoutMs: durationToMs(a.timeout),
    environmentVariables: { ...a.environmentVariables },
    prompt: a.prompt,
    inputFields: a.inputFields.map(mapDispatchInput),
    matrixValues: { ...a.matrixValues },
    errorType: a.errorType,
    errorReason: a.errorReason,
    resources: a.resources ? { cpu: a.resources.cpu, memory: a.resources.memory } : undefined,
  };
}

function mapActionGraphEntry(e: ProtoActionGraphEntry): ActionGraphEntry {
  return {
    kind: e.kind,
    level: e.level,
    action: e.action ? mapRunAction(e.action) : undefined,
    fanoutKind: e.fanoutKind,
    aggregateState: e.aggregateState,
    aggregateStartedAt: optTimestampToDate(e.aggregateStartedAt),
    aggregateFinishedAt: optTimestampToDate(e.aggregateFinishedAt),
    count: e.count,
    label: e.label,
  };
}

function mapActionGraph(g: ProtoActionGraph | undefined): ActionGraph {
  return {
    entries: g ? g.entries.map(mapActionGraphEntry) : [],
  };
}

export function mapAnnotation(a: ProtoAnnotation): Annotation {
  return {
    id: a.id,
    runId: a.runId,
    actionId: a.actionId,
    style: a.style,
    body: a.body,
    createdAt: optTimestampToDate(a.createdAt),
  };
}

export function mapRunSnapshot(res: GetRunResponse): RunSnapshot {
  return {
    run: mapRun(res.run!),
    graph: mapActionGraph(res.graph),
    commitUrl: res.commitUrl,
    headCommitUrl: res.headCommitUrl,
    pullRequestUrl: res.pullRequestUrl,
    supersededActionIds: { ...res.supersededActionIds },
    annotations: res.annotations.map(mapAnnotation),
  };
}

export function mapMetadata(m: ProtoMetadata): Metadata {
  return {
    flowId: m.flowId,
    scope: m.scope,
    key: m.key,
    value: m.value,
    runId: m.runId,
    actionId: m.actionId,
    createdAt: optTimestampToDate(m.createdAt),
    updatedAt: optTimestampToDate(m.updatedAt),
  };
}

export function mapSecret(s: ProtoWorkspaceSecret): WorkspaceSecret {
  return {
    id: s.id,
    name: s.name,
    workspaceId: s.workspaceId,
    createdBy: s.createdBy,
    createdAt: optTimestampToDate(s.createdAt),
    updatedAt: optTimestampToDate(s.updatedAt),
  };
}

export function mapSecretEvent(e: ProtoWorkspaceSecretEvent): WorkspaceSecretEvent {
  return {
    id: e.id,
    eventType: e.eventType,
    secretNames: [...e.secretNames],
    actorId: e.actorId,
    actionId: e.actionId,
    runId: e.runId,
    createdAt: optTimestampToDate(e.createdAt) ?? new Date(0),
    actorDisplay: e.actorDisplay,
    flowName: e.flowName,
    runNumber: e.runNumber,
    actionLabel: e.actionLabel,
  };
}

export function mapVariable(v: ProtoWorkspaceVariable): WorkspaceVariable {
  return {
    id: v.id,
    name: v.name,
    value: v.value,
    workspaceId: v.workspaceId,
    createdBy: v.createdBy,
    createdAt: optTimestampToDate(v.createdAt),
    updatedAt: optTimestampToDate(v.updatedAt),
  };
}
