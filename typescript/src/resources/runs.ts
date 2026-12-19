import type { Client } from "@connectrpc/connect";
import { sleepWithSignal } from "../auth.js";
import { EnactrError, mapConnectError } from "../errors.js";
import type { RunService } from "../generated/enactr/v1/run_pb.js";
import {
  mapAnnotation,
  mapDispatchInputs,
  mapRun,
  mapRunAction,
  mapRunSnapshot,
} from "../mappers.js";
import {
  toConnectCallOptions,
  type Annotation,
  type AnnotationStyle,
  type CallOptions,
  type DispatchInputs,
  type Run,
  type RunAction,
  type RunPage,
  type RunSnapshot,
} from "../types.js";
import { validateFlowRef, validateRunNumber } from "../validation.js";

export interface CreateRunInput {
  flowRef: string;
  ref?: string;
  env?: Readonly<Record<string, string>>;
  metaData?: Readonly<Record<string, string>>;
  inputs?: Readonly<Record<string, string>>;
}

export interface ListRunsParams {
  flowRef?: string;
  state?: string;
  pageSize?: number;
  pageToken?: string;
}

export interface WaitOptions extends CallOptions {
  stopOnBlocked?: boolean;
  maxPollIntervalMs?: number;
  onUpdate?: (snapshot: RunSnapshot) => void | Promise<void>;
  onBlockedAction?: (action: RunAction) => void | Promise<void>;
}

export interface RetryRunOptions {
  failedOnly?: boolean;
}

export interface UnblockActionOptions {
  fields?: Readonly<Record<string, string>>;
}

export interface CreateAnnotationInput {
  runId: string;
  actionId?: string;
  style: AnnotationStyle;
  body: string;
}

export interface RunsResourceClock {
  readonly now: () => number;
  readonly sleep: (ms: number, signal?: AbortSignal) => Promise<void>;
  readonly random: () => number;
}

function snapshotSignature(snap: RunSnapshot): string {
  const parts = [`run:${snap.run.state}`];
  for (const entry of snap.graph.entries) {
    if (entry.action) {
      parts.push(`${entry.action.id}:${entry.action.state}`);
    }
  }
  return parts.join("|");
}

function hasBlockedState(snap: RunSnapshot): boolean {
  return snap.run.state === "blocked" || snap.graph.entries.some((e) => e.action?.state === "blocked");
}

const DEFAULT_RPC_TIMEOUT_MS = 30_000;

function computeAdaptivePollMs(elapsedMs: number, maxPollIntervalMs: number | undefined, random: () => number): number {
  const base = elapsedMs < 30_000 ? 1_000 : elapsedMs < 120_000 ? 2_000 : 5_000;
  let delay = Math.round(base * (0.8 + random() * 0.4));
  if (maxPollIntervalMs !== undefined && maxPollIntervalMs > 0) {
    delay = Math.min(delay, maxPollIntervalMs);
  }
  return Math.max(1, delay);
}

export class RunsResource {
  readonly #rpc: Client<typeof RunService>;
  readonly #clock: RunsResourceClock;
  readonly #defaultTimeoutMs: number;

  constructor(
    rpc: Client<typeof RunService>,
    clock?: Partial<RunsResourceClock>,
    defaultTimeoutMs?: number,
  ) {
    this.#rpc = rpc;
    this.#clock = {
      now: clock?.now ?? Date.now,
      sleep: clock?.sleep ?? sleepWithSignal,
      random: clock?.random ?? Math.random,
    };
    this.#defaultTimeoutMs =
      defaultTimeoutMs !== undefined && defaultTimeoutMs > 0 ? defaultTimeoutMs : DEFAULT_RPC_TIMEOUT_MS;
  }

  async create(input: CreateRunInput, opts?: CallOptions): Promise<Run> {
    validateFlowRef(input.flowRef);
    try {
      const res = await this.#rpc.createRun(
        {
          flowRef: input.flowRef,
          ref: input.ref ?? "",
          env: input.env ? { ...input.env } : {},
          metaData: input.metaData ? { ...input.metaData } : {},
          inputs: input.inputs ? { ...input.inputs } : {},
        },
        toConnectCallOptions(opts),
      );
      if (!res.run) {
        throw new EnactrError("unknown", "CreateRun response missing run");
      }
      return mapRun(res.run);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async getDispatchInputs(flowRef: string, ref?: string, opts?: CallOptions): Promise<DispatchInputs> {
    validateFlowRef(flowRef);
    try {
      const res = await this.#rpc.getDispatchInputs(
        { flowRef, ref: ref ?? "" },
        toConnectCallOptions(opts),
      );
      return mapDispatchInputs(res);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async get(flowRef: string, runNumber: number, opts?: CallOptions): Promise<RunSnapshot> {
    validateFlowRef(flowRef);
    validateRunNumber(runNumber);
    try {
      const res = await this.#rpc.getRun({ flowRef, runNumber }, toConnectCallOptions(opts));
      if (!res.run) {
        throw new EnactrError("not_found", `Run not found: ${flowRef}#${runNumber}`);
      }
      return mapRunSnapshot(res);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async list(params?: ListRunsParams, opts?: CallOptions): Promise<RunPage> {
    try {
      const res = await this.#rpc.listRuns(
        {
          flowRef: params?.flowRef ?? "",
          state: params?.state ?? "",
          pageSize: params?.pageSize ?? 0,
          pageToken: params?.pageToken ?? "",
        },
        toConnectCallOptions(opts),
      );
      return {
        runs: res.runs.map(mapRun),
        nextPageToken: res.nextPageToken,
      };
    } catch (err) {
      mapConnectError(err);
    }
  }

  async *iterate(
    params?: Omit<ListRunsParams, "pageToken">,
    opts?: CallOptions,
  ): AsyncIterable<Run> {
    let pageToken = "";
    while (true) {
      opts?.signal?.throwIfAborted();
      const page = await this.list({ ...params, pageToken }, opts);
      if (page.runs.length === 0) {
        return;
      }
      for (const run of page.runs) {
        yield run;
      }
      if (!page.nextPageToken) {
        return;
      }
      pageToken = page.nextPageToken;
    }
  }

  async wait(flowRef: string, runNumber: number, opts?: WaitOptions): Promise<RunSnapshot> {
    validateFlowRef(flowRef);
    validateRunNumber(runNumber);
    const startMs = this.#clock.now();
    const deadlineMs = opts?.timeoutMs !== undefined ? startMs + opts.timeoutMs : undefined;
    let lastSig: string | undefined;
    const seenBlockedActions = new Set<string>();

    while (true) {
      opts?.signal?.throwIfAborted();
      let getTimeoutMs: number | undefined;
      if (deadlineMs !== undefined) {
        const remainingMs = deadlineMs - this.#clock.now();
        if (remainingMs <= 0) {
          throw new EnactrError(
            "unavailable",
            `Timed out waiting for run ${flowRef}#${runNumber} after ${opts!.timeoutMs}ms`,
          );
        }
        getTimeoutMs = Math.min(this.#defaultTimeoutMs, remainingMs);
      }

      const snapshot = await this.get(flowRef, runNumber, {
        signal: opts?.signal,
        timeoutMs: getTimeoutMs,
      });

      const sig = snapshotSignature(snapshot);
      if (sig !== lastSig) {
        lastSig = sig;
        if (opts?.onUpdate) {
          await opts.onUpdate(snapshot);
        }
      }

      if (opts?.onBlockedAction) {
        for (const entry of snapshot.graph.entries) {
          const action = entry.action;
          if (action && action.state === "blocked" && !seenBlockedActions.has(action.id)) {
            seenBlockedActions.add(action.id);
            await opts.onBlockedAction(action);
          }
        }
      }

      if (snapshot.run.isTerminal) {
        return snapshot;
      }
      if (opts?.stopOnBlocked && hasBlockedState(snapshot)) {
        return snapshot;
      }

      const elapsedMs = this.#clock.now() - startMs;
      let delayMs = computeAdaptivePollMs(elapsedMs, opts?.maxPollIntervalMs, this.#clock.random);
      if (deadlineMs !== undefined) {
        const remainingMs = deadlineMs - this.#clock.now();
        if (remainingMs <= 0) {
          throw new EnactrError(
            "unavailable",
            `Timed out waiting for run ${flowRef}#${runNumber} after ${opts!.timeoutMs}ms`,
          );
        }
        delayMs = Math.min(delayMs, remainingMs);
      }
      await this.#clock.sleep(delayMs, opts?.signal);
    }
  }

  async cancel(flowRef: string, runNumber: number, opts?: CallOptions): Promise<Run> {
    validateFlowRef(flowRef);
    validateRunNumber(runNumber);
    try {
      const res = await this.#rpc.cancelRun({ flowRef, runNumber }, toConnectCallOptions(opts));
      if (!res.run) {
        throw new EnactrError("unknown", "CancelRun response missing run");
      }
      return mapRun(res.run);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async retry(
    flowRef: string,
    runNumber: number,
    retryOpts?: RetryRunOptions,
    opts?: CallOptions,
  ): Promise<Run> {
    validateFlowRef(flowRef);
    validateRunNumber(runNumber);
    try {
      const res = await this.#rpc.retryRun(
        { flowRef, runNumber, failedOnly: retryOpts?.failedOnly ?? false },
        toConnectCallOptions(opts),
      );
      if (!res.run) {
        throw new EnactrError("unknown", "RetryRun response missing run");
      }
      return mapRun(res.run);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async approve(runRef: string, opts?: CallOptions): Promise<Run> {
    try {
      const res = await this.#rpc.approveRun({ runRef }, toConnectCallOptions(opts));
      if (!res.run) {
        throw new EnactrError("unknown", "ApproveRun response missing run");
      }
      return mapRun(res.run);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async unblock(
    actionId: string,
    unblockOpts?: UnblockActionOptions,
    opts?: CallOptions,
  ): Promise<RunAction> {
    try {
      const res = await this.#rpc.unblockAction(
        { actionId, fields: unblockOpts?.fields ? { ...unblockOpts.fields } : {} },
        toConnectCallOptions(opts),
      );
      if (!res.action) {
        throw new EnactrError("unknown", "UnblockAction response missing action");
      }
      return mapRunAction(res.action);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async setMetadata(runId: string, key: string, value: string, opts?: CallOptions): Promise<void> {
    try {
      await this.#rpc.setMetaData({ runId, key, value }, toConnectCallOptions(opts));
    } catch (err) {
      mapConnectError(err);
    }
  }

  async getMetadata(runId: string, key: string, opts?: CallOptions): Promise<string> {
    try {
      const res = await this.#rpc.getMetaData({ runId, key }, toConnectCallOptions(opts));
      return res.value;
    } catch (err) {
      mapConnectError(err);
    }
  }

  async annotate(input: CreateAnnotationInput, opts?: CallOptions): Promise<Annotation> {
    try {
      const res = await this.#rpc.createAnnotation(
        {
          runId: input.runId,
          actionId: input.actionId ?? "",
          style: input.style,
          body: input.body,
        },
        toConnectCallOptions(opts),
      );
      if (!res.annotation) {
        throw new EnactrError("unknown", "CreateAnnotation response missing annotation");
      }
      return mapAnnotation(res.annotation);
    } catch (err) {
      mapConnectError(err);
    }
  }
}
