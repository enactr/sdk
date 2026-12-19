import type { CallOptions as ConnectCallOptions } from "@connectrpc/connect";
import type { FlowHealth } from "./generated/enactr/v1/flow_pb.js";
import type { ActionGraphEntryKind, ActionGraphFanoutKind } from "./generated/enactr/v1/run_pb.js";

export interface CallOptions {
  signal?: AbortSignal;
  timeoutMs?: number;
}

export function toConnectCallOptions(opts?: CallOptions): ConnectCallOptions | undefined {
  if (!opts) {
    return undefined;
  }
  const out: ConnectCallOptions = {};
  if (opts.signal !== undefined) {
    out.signal = opts.signal;
  }
  if (opts.timeoutMs !== undefined) {
    out.timeoutMs = opts.timeoutMs;
  }
  return out;
}

export interface FlowInfo {
  readonly id: string;
  readonly createdAt?: Date;
  readonly updatedAt?: Date;
  readonly workspaceId: string;
  readonly concurrency: number;
  readonly health: FlowHealth;
  readonly lastRunAt?: Date;
  readonly lastRunNumber: number;
  readonly nextScheduledAt?: Date;
  readonly scheduled: boolean;
  readonly source: string;
  readonly owner: string;
  readonly repo: string;
  readonly path: string;
  readonly file: string;
  readonly displayName: string;
  readonly onDefaultBranch: boolean;
  readonly state: string;
  readonly flowRef: string;
}

export interface FlowPage {
  readonly flows: FlowInfo[];
  readonly nextPageToken: string;
  readonly totalCount: number;
}

export interface FlowSource {
  readonly content: string;
  readonly sha: string;
}

export interface PutFlowResult {
  readonly flow: FlowInfo;
  readonly sha: string;
}

export interface DispatchInput {
  readonly name: string;
  readonly type: string;
  readonly description: string;
  readonly required: boolean;
  readonly default: string;
  readonly options: string[];
}

export interface DispatchInputs {
  readonly ref: string;
  readonly refType: string;
  readonly sha: string;
  readonly inputs: DispatchInput[];
}

export interface RunResources {
  readonly cpu: string;
  readonly memory: string;
}

export interface Run {
  readonly id: string;
  readonly flowId: string;
  readonly number: number;
  readonly attempt: number;
  readonly state: string;
  readonly isTerminal: boolean;
  readonly eventName: string;
  readonly eventAction: string;
  readonly ref: string;
  readonly refName: string;
  readonly refType: string;
  readonly sha: string;
  readonly message: string;
  readonly definitionSha: string;
  readonly definitionBlobSha: string;
  readonly headRef: string;
  readonly baseRef: string;
  readonly headSha: string;
  readonly pullRequestNumber: number;
  readonly headRepository: string;
  readonly actor: string;
  readonly triggeringActor: string;
  readonly trusted: boolean;
  readonly inputs: Record<string, string>;
  readonly triggerId: string;
  readonly triggeredAt?: Date;
  readonly env: Record<string, string>;
  readonly metaData: Record<string, string>;
  readonly createdAt?: Date;
  readonly startedAt?: Date;
  readonly finishedAt?: Date;
  readonly actorUserId: string;
  readonly triggeringActorUserId: string;
}

export interface RunAction {
  readonly id: string;
  readonly runId: string;
  readonly key: string;
  readonly label: string;
  readonly actionType: string;
  readonly state: string;
  readonly command: string;
  readonly image: string;
  readonly agentQuery: Record<string, string>;
  readonly env: Record<string, string>;
  readonly dependsOn: string[];
  readonly parentGroupId: string;
  readonly sortOrder: number;
  readonly exitCode: number;
  readonly agentId: string;
  readonly retryCount: number;
  readonly maxRetries: number;
  readonly parallelism: number;
  readonly parallelIndex: number;
  readonly priority: number;
  readonly createdAt?: Date;
  readonly startedAt?: Date;
  readonly finishedAt?: Date;
  readonly isTerminal: boolean;
  readonly generatedByActionId: string;
  readonly timeoutMs?: number;
  readonly environmentVariables: Record<string, string>;
  readonly prompt: string;
  readonly inputFields: DispatchInput[];
  readonly matrixValues: Record<string, string>;
  readonly errorType: string;
  readonly errorReason: string;
  readonly resources?: RunResources;
}

export interface ActionGraphEntry {
  readonly kind: ActionGraphEntryKind;
  readonly level: number;
  readonly action?: RunAction;
  readonly fanoutKind: ActionGraphFanoutKind;
  readonly aggregateState: string;
  readonly aggregateStartedAt?: Date;
  readonly aggregateFinishedAt?: Date;
  readonly count: number;
  readonly label: string;
}

export interface ActionGraph {
  readonly entries: ActionGraphEntry[];
}

export type AnnotationStyle = "info" | "warning" | "error" | "success";

export interface Annotation {
  readonly id: string;
  readonly runId: string;
  readonly actionId: string;
  readonly style: string;
  readonly body: string;
  readonly createdAt?: Date;
}

export interface RunSnapshot {
  readonly run: Run;
  readonly graph: ActionGraph;
  readonly commitUrl: string;
  readonly headCommitUrl: string;
  readonly pullRequestUrl: string;
  readonly supersededActionIds: Record<string, string>;
  readonly annotations: Annotation[];
}

export interface RunPage {
  readonly runs: Run[];
  readonly nextPageToken: string;
}

export interface Metadata {
  readonly flowId: string;
  readonly scope: string;
  readonly key: string;
  readonly value: string;
  readonly runId: string;
  readonly actionId: string;
  readonly createdAt?: Date;
  readonly updatedAt?: Date;
}

export interface WorkspaceSecret {
  readonly id: string;
  readonly name: string;
  readonly workspaceId: string;
  readonly createdBy: string;
  readonly createdAt?: Date;
  readonly updatedAt?: Date;
}

export interface WorkspaceSecretEvent {
  readonly id: bigint;
  readonly eventType: string;
  readonly secretNames: string[];
  readonly actorId: string;
  readonly actionId: string;
  readonly runId: string;
  readonly createdAt: Date;
  readonly actorDisplay: string;
  readonly flowName: string;
  readonly runNumber: number;
  readonly actionLabel: string;
}

export interface WorkspaceVariable {
  readonly id: string;
  readonly name: string;
  readonly value: string;
  readonly workspaceId: string;
  readonly createdBy: string;
  readonly createdAt?: Date;
  readonly updatedAt?: Date;
}

export interface UploadActionsResult {
  readonly actionsCreated: number;
  readonly insertedActions: RunAction[];
}
