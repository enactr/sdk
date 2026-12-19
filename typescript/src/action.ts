import { createClient, type Client, type Transport } from "@connectrpc/connect";
import { assertNoDualEnvTokens, validateServerUrl } from "./auth.js";
import { EnactrError, mapConnectError } from "./errors.js";
import type { Action } from "./flow/actions.js";
import { actionsToYaml } from "./flow/serialize.js";
import { ActionContextService } from "./generated/enactr/runtime/v1/action_context_pb.js";
import { MetadataService } from "./generated/enactr/v1/metadata_pb.js";
import { RunService } from "./generated/enactr/v1/run_pb.js";
import { mapAnnotation, mapMetadata, mapRunAction } from "./mappers.js";
import { createEnactrTransport } from "./transport.js";
import {
  toConnectCallOptions,
  type Annotation,
  type AnnotationStyle,
  type CallOptions,
  type Metadata,
  type UploadActionsResult,
} from "./types.js";
import { validateMetadataKey, validateMetadataValue } from "./validation.js";

const INSPECT_CUSTOM = Symbol.for("nodejs.util.inspect.custom");

export interface ActionContextOptions {
  /** Optional environment map override (defaults to process.env). */
  env?: Record<string, string | undefined>;
  /** Required for non-loopback http:// origins. */
  allowInsecureHttp?: boolean;
  /** Default per-call timeout in milliseconds (default: 30_000). */
  timeoutMs?: number;
  /** Optional custom Connect transport override (e.g., for testing). */
  transport?: Transport;
  /** Optional custom fetch implementation (defaults to globalThis.fetch). */
  fetch?: typeof fetch;
}

export interface ActionFlowMetadataOptions extends CallOptions {
  flowRef?: string;
  scope?: string;
}

export interface ActionAnnotateInput {
  style: AnnotationStyle;
  body: string;
  runLevel?: boolean;
}

function readProcessEnv(): Record<string, string | undefined> {
  return typeof process !== "undefined" && process.env ? process.env : {};
}

function optEnv(env: Record<string, string | undefined>, key: string): string | undefined {
  const val = env[key]?.trim();
  return val ? val : undefined;
}

function parseStrictInt(value: string | undefined, envName: string): number | undefined {
  const trimmed = value?.trim();
  if (!trimmed) return undefined;
  if (!/^-?\d+$/.test(trimmed)) {
    throw new EnactrError("config", `Invalid integer in ${envName}: ${trimmed}`);
  }
  const n = Number.parseInt(trimmed, 10);
  if (!Number.isSafeInteger(n)) {
    throw new EnactrError("config", `Integer out of range in ${envName}: ${trimmed}`);
  }
  return n;
}

function parseOptBool(value: string | undefined, envName: string): boolean | undefined {
  const trimmed = value?.trim();
  if (!trimmed) return undefined;
  const lower = trimmed.toLowerCase();
  if (lower === "true" || lower === "1" || lower === "yes") return true;
  if (lower === "false" || lower === "0" || lower === "no") return false;
  throw new EnactrError("config", `Invalid boolean in ${envName}: ${trimmed}`);
}

function parseJsonStringMap(raw: string | undefined, envName: string): Readonly<Record<string, string>> {
  if (!raw || !raw.trim()) return {};
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (err) {
    throw new EnactrError("config", `Invalid JSON in ${envName}`, { cause: err });
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new EnactrError("config", `${envName} must be a JSON object`);
  }
  const out: Record<string, string> = {};
  for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
    out[k] = typeof v === "string" ? v : v === null || v === undefined ? "" : String(v);
  }
  return out;
}

export class ActionContext {
  readonly runId: string;
  readonly runNumber: number;
  readonly runAttempt: number;
  readonly runMessage: string;
  readonly runUrl: string;
  readonly actionId: string;
  readonly actionKey: string;
  readonly label: string;
  readonly flowId: string;
  readonly flow: string;
  /** Note: GitHub-Actions format for git runs (`owner/repo/.enactr/flows/x.yaml@ref`), not `github://...`. */
  readonly flowRef: string;
  readonly flowSha: string;
  readonly workspace?: string;
  readonly ref: string;
  readonly refName: string;
  readonly branch: string;
  readonly tag?: string;
  readonly refType: string;
  readonly sha: string;
  readonly commit: string;
  readonly eventName: string;
  readonly eventAction: string;
  readonly eventPath?: string;
  readonly pullRequest?: number;
  readonly trusted?: boolean;
  readonly cacheDir?: string;
  readonly inputs: Readonly<Record<string, string>>;
  readonly unblockInputs: Readonly<Record<string, string>>;
  readonly baseRef?: string;
  readonly headRef?: string;
  readonly headSha?: string;
  readonly repository: string;
  readonly repositoryOwner: string;
  readonly repositoryId: string;
  readonly repositoryUrl: string;
  readonly repositorySshUrl: string;
  readonly actor: string;
  readonly triggeringActor: string;
  readonly parallelJob?: number;
  readonly parallelJobCount?: number;
  readonly agentId: string;
  readonly agentName: string;

  readonly #serverUrl: string;
  readonly #actionCtxRpc: Client<typeof ActionContextService>;
  readonly #runRpc: Client<typeof RunService>;
  readonly #metadataRpc: Client<typeof MetadataService>;

  private constructor(
    env: Record<string, string | undefined>,
    serverUrl: string,
    transport: Transport,
  ) {
    this.#serverUrl = serverUrl;
    this.#actionCtxRpc = createClient(ActionContextService, transport);
    this.#runRpc = createClient(RunService, transport);
    this.#metadataRpc = createClient(MetadataService, transport);

    this.runId = env["ENACTR_RUN_ID"] ?? "";
    this.runNumber = parseStrictInt(env["ENACTR_RUN_NUMBER"], "ENACTR_RUN_NUMBER") ?? 0;
    this.runAttempt = parseStrictInt(env["ENACTR_RUN_ATTEMPT"], "ENACTR_RUN_ATTEMPT") ?? 0;
    this.runMessage = env["ENACTR_RUN_MESSAGE"] ?? "";
    this.runUrl = env["ENACTR_RUN_URL"] ?? "";
    this.actionId = env["ENACTR_ACTION_ID"] ?? "";
    this.actionKey = env["ENACTR_ACTION_KEY"] ?? "";
    this.label = env["ENACTR_LABEL"] ?? "";
    this.flowId = env["ENACTR_FLOW_ID"] ?? "";
    this.flow = env["ENACTR_FLOW"] ?? "";
    this.flowRef = env["ENACTR_FLOW_REF"] ?? "";
    this.flowSha = env["ENACTR_FLOW_SHA"] ?? "";
    this.workspace = optEnv(env, "ENACTR_WORKSPACE");
    this.ref = env["ENACTR_REF"] ?? "";
    this.refName = optEnv(env, "ENACTR_REF_NAME") ?? optEnv(env, "ENACTR_BRANCH") ?? "";
    this.branch = this.refName;
    this.tag = optEnv(env, "ENACTR_TAG");
    this.refType = env["ENACTR_REF_TYPE"] ?? "";
    this.sha = optEnv(env, "ENACTR_SHA") ?? optEnv(env, "ENACTR_COMMIT") ?? "";
    this.commit = this.sha;
    this.eventName = env["ENACTR_EVENT_NAME"] ?? "";
    this.eventAction = env["ENACTR_EVENT_ACTION"] ?? "";
    this.eventPath = optEnv(env, "ENACTR_EVENT_PATH");
    this.pullRequest =
      optEnv(env, "ENACTR_PULL_REQUEST") !== undefined
        ? parseStrictInt(env["ENACTR_PULL_REQUEST"], "ENACTR_PULL_REQUEST")
        : parseStrictInt(env["ENACTR_PR_NUMBER"], "ENACTR_PR_NUMBER");
    this.trusted = parseOptBool(env["ENACTR_TRUSTED"], "ENACTR_TRUSTED");
    this.cacheDir = optEnv(env, "ENACTR_CACHE_DIR");
    this.inputs = parseJsonStringMap(env["ENACTR_INPUTS"], "ENACTR_INPUTS");
    this.unblockInputs = parseJsonStringMap(env["ENACTR_UNBLOCK_INPUTS"], "ENACTR_UNBLOCK_INPUTS");
    this.baseRef = optEnv(env, "ENACTR_BASE_REF");
    this.headRef = optEnv(env, "ENACTR_HEAD_REF");
    this.headSha = optEnv(env, "ENACTR_HEAD_SHA");
    this.repository = env["ENACTR_REPOSITORY"] ?? "";
    this.repositoryOwner = env["ENACTR_REPOSITORY_OWNER"] ?? "";
    this.repositoryId = env["ENACTR_REPOSITORY_ID"] ?? "";
    this.repositoryUrl = env["ENACTR_REPOSITORY_URL"] ?? "";
    this.repositorySshUrl = env["ENACTR_REPOSITORY_SSH_URL"] ?? "";
    this.actor = env["ENACTR_ACTOR"] ?? "";
    this.triggeringActor = env["ENACTR_TRIGGERING_ACTOR"] ?? "";
    this.parallelJob = parseStrictInt(env["ENACTR_PARALLEL_JOB"], "ENACTR_PARALLEL_JOB");
    this.parallelJobCount = parseStrictInt(env["ENACTR_PARALLEL_JOB_COUNT"], "ENACTR_PARALLEL_JOB_COUNT");
    this.agentId = env["ENACTR_AGENT_ID"] ?? "";
    this.agentName = env["ENACTR_AGENT_NAME"] ?? "";
  }

  static fromEnv(options?: ActionContextOptions): ActionContext {
    const env = options?.env ?? readProcessEnv();
    assertNoDualEnvTokens(env);
    const actionToken = env["ENACTR_ACTION_TOKEN"]?.trim();
    if (!actionToken) {
      throw new EnactrError("config", "ENACTR_ACTION_TOKEN is required for ActionContext.fromEnv()");
    }
    const rawUrl = optEnv(env, "ENACTR_SERVER_URL") ?? optEnv(env, "ENACTR_URL");
    const serverUrl = options?.transport
      ? rawUrl?.trim() || "custom-transport"
      : validateServerUrl(rawUrl, options?.allowInsecureHttp ?? false);
    const transport =
      options?.transport ??
      createEnactrTransport({
        serverUrl,
        auth: { kind: "direct_bearer", bearerToken: actionToken },
        timeoutMs: options?.timeoutMs,
        fetchFn: options?.fetch,
      });
    return new ActionContext(env, serverUrl, transport);
  }

  async readEvent<T = Record<string, unknown>>(opts?: { signal?: AbortSignal }): Promise<T | undefined> {
    opts?.signal?.throwIfAborted();
    if (!this.eventPath) return undefined;
    const { readFile } = await import("node:fs/promises");
    return JSON.parse(await readFile(this.eventPath, { encoding: "utf8", signal: opts?.signal })) as T;
  }

  async uploadActions(actions: readonly Action[] | string, opts?: CallOptions): Promise<UploadActionsResult> {
    const actionsYaml = typeof actions === "string" ? actions : actionsToYaml(actions);
    if (!actionsYaml.trim()) {
      throw new EnactrError("invalid_argument", "actionsYaml must not be empty");
    }
    try {
      const res = await this.#actionCtxRpc.uploadActions(
        { runId: this.runId, actionId: this.actionId, actionsYaml },
        toConnectCallOptions(opts),
      );
      return { actionsCreated: res.actionsCreated, insertedActions: res.insertedActions.map(mapRunAction) };
    } catch (err) {
      mapConnectError(err);
    }
  }

  async setRunMetadata(key: string, value: string, opts?: CallOptions): Promise<void> {
    try {
      await this.#runRpc.setMetaData({ runId: this.runId, key, value }, toConnectCallOptions(opts));
    } catch (err) {
      mapConnectError(err);
    }
  }

  async getRunMetadata(key: string, opts?: CallOptions): Promise<string> {
    try {
      const res = await this.#runRpc.getMetaData({ runId: this.runId, key }, toConnectCallOptions(opts));
      return res.value;
    } catch (err) {
      mapConnectError(err);
    }
  }

  async setFlowMetadata(key: string, value: string, opts?: CallOptions): Promise<Metadata> {
    validateMetadataKey(key);
    validateMetadataValue(value);
    try {
      const res = await this.#actionCtxRpc.setMetadata({ key, value }, toConnectCallOptions(opts));
      if (!res.metadata) {
        throw new EnactrError("unknown", "SetMetadata response missing metadata");
      }
      return mapMetadata(res.metadata);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async getFlowMetadata(key: string, opts?: ActionFlowMetadataOptions): Promise<Metadata> {
    validateMetadataKey(key);
    try {
      const res = await this.#metadataRpc.getMetadata(
        {
          flowRef: opts?.flowRef ?? "",
          key,
          ...(opts?.scope !== undefined ? { scope: opts.scope } : {}),
        },
        toConnectCallOptions(opts),
      );
      if (!res.metadata) {
        throw new EnactrError("not_found", `Metadata key not found: ${key}`);
      }
      return mapMetadata(res.metadata);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async listFlowMetadata(opts?: ActionFlowMetadataOptions): Promise<Metadata[]> {
    try {
      const res = await this.#metadataRpc.listMetadata(
        {
          flowRef: opts?.flowRef ?? "",
          ...(opts?.scope !== undefined ? { scope: opts.scope } : {}),
        },
        toConnectCallOptions(opts),
      );
      return res.metadata.map(mapMetadata);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async annotate(input: ActionAnnotateInput, opts?: CallOptions): Promise<Annotation> {
    try {
      const res = await this.#runRpc.createAnnotation(
        { runId: this.runId, actionId: input.runLevel ? "" : this.actionId, style: input.style, body: input.body },
        toConnectCallOptions(opts),
      );
      if (!res.annotation) throw new EnactrError("unknown", "CreateAnnotation response missing annotation");
      return mapAnnotation(res.annotation);
    } catch (err) {
      mapConnectError(err);
    }
  }

  toString(): string {
    return `ActionContext(serverUrl=${this.#serverUrl}, runId=${this.runId}, actionId=${this.actionId}, token=[REDACTED])`;
  }

  toJSON(): Record<string, unknown> {
    return {
      serverUrl: this.#serverUrl,
      runId: this.runId,
      runNumber: this.runNumber,
      actionId: this.actionId,
      actionKey: this.actionKey,
      flowId: this.flowId,
      flowRef: this.flowRef,
      token: "[REDACTED]",
    };
  }

  [INSPECT_CUSTOM](): string {
    return this.toString();
  }
}

export { EnactrError, isEnactrError, type EnactrErrorCode } from "./errors.js";
export type { Annotation, AnnotationStyle, CallOptions, Metadata, RunAction, UploadActionsResult } from "./types.js";
