import type { Client } from "@connectrpc/connect";
import { EnactrError, mapConnectError } from "../errors.js";
import { Flow } from "../flow/flow.js";
import type { FlowHealth, FlowService, FlowSort } from "../generated/enactr/v1/flow_pb.js";
import { mapFlow } from "../mappers.js";
import { validateFlowRef } from "../validation.js";
import {
  toConnectCallOptions,
  type CallOptions,
  type FlowInfo,
  type FlowPage,
  type FlowSource,
  type PutFlowResult,
} from "../types.js";

export interface ListFlowsParams {
  pageSize?: number;
  pageToken?: string;
  query?: string;
  health?: readonly FlowHealth[];
  idleDays?: number;
  sort?: FlowSort;
  repositoryRef?: string;
}

export class FlowsResource {
  readonly #rpc: Client<typeof FlowService>;

  constructor(rpc: Client<typeof FlowService>) {
    this.#rpc = rpc;
  }

  async get(flowRef: string, opts?: CallOptions): Promise<FlowInfo> {
    validateFlowRef(flowRef);
    try {
      const res = await this.#rpc.getFlow({ flowRef }, toConnectCallOptions(opts));
      if (!res.flow) {
        throw new EnactrError("not_found", `Flow not found: ${flowRef}`);
      }
      return mapFlow(res.flow);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async list(params?: ListFlowsParams, opts?: CallOptions): Promise<FlowPage> {
    try {
      const res = await this.#rpc.listFlows(
        {
          pageSize: params?.pageSize ?? 0,
          pageToken: params?.pageToken ?? "",
          query: params?.query ?? "",
          health: params?.health ? [...params.health] : [],
          idleDays: params?.idleDays ?? 0,
          sort: params?.sort ?? 0,
          repositoryRef: params?.repositoryRef ?? "",
        },
        toConnectCallOptions(opts),
      );
      return {
        flows: res.flows.map(mapFlow),
        nextPageToken: res.nextPageToken,
        totalCount: res.totalCount,
      };
    } catch (err) {
      mapConnectError(err);
    }
  }

  async *iterate(
    params?: Omit<ListFlowsParams, "pageToken">,
    opts?: CallOptions,
  ): AsyncIterable<FlowInfo> {
    let pageToken = "";
    while (true) {
      opts?.signal?.throwIfAborted();
      const page = await this.list({ ...params, pageToken }, opts);
      if (page.flows.length === 0) {
        return;
      }
      for (const flow of page.flows) {
        yield flow;
      }
      if (!page.nextPageToken) {
        return;
      }
      pageToken = page.nextPageToken;
    }
  }

  async put(flowRef: string, definition: Flow | string, opts?: CallOptions): Promise<PutFlowResult> {
    validateFlowRef(flowRef);
    const content = definition instanceof Flow ? definition.toYaml() : definition;
    try {
      const res = await this.#rpc.putFlow({ flowRef, content }, toConnectCallOptions(opts));
      if (!res.flow) {
        throw new EnactrError("unknown", "PutFlow response missing flow");
      }
      return {
        flow: mapFlow(res.flow),
        sha: res.sha,
      };
    } catch (err) {
      mapConnectError(err);
    }
  }

  async getSource(flowRef: string, opts?: CallOptions): Promise<FlowSource> {
    validateFlowRef(flowRef);
    try {
      const res = await this.#rpc.getFlowSource({ flowRef }, toConnectCallOptions(opts));
      return {
        content: res.content,
        sha: res.sha,
      };
    } catch (err) {
      mapConnectError(err);
    }
  }

  async delete(flowRef: string, opts?: CallOptions): Promise<void> {
    validateFlowRef(flowRef);
    try {
      await this.#rpc.deleteFlow({ flowRef }, toConnectCallOptions(opts));
    } catch (err) {
      mapConnectError(err);
    }
  }

  async disable(flowRef: string, reason?: string, opts?: CallOptions): Promise<FlowInfo> {
    validateFlowRef(flowRef);
    try {
      const res = await this.#rpc.disableFlow(
        { flowRef, reason: reason ?? "" },
        toConnectCallOptions(opts),
      );
      if (!res.flow) {
        throw new EnactrError("unknown", "DisableFlow response missing flow");
      }
      return mapFlow(res.flow);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async enable(flowRef: string, opts?: CallOptions): Promise<FlowInfo> {
    validateFlowRef(flowRef);
    try {
      const res = await this.#rpc.enableFlow({ flowRef }, toConnectCallOptions(opts));
      if (!res.flow) {
        throw new EnactrError("unknown", "EnableFlow response missing flow");
      }
      return mapFlow(res.flow);
    } catch (err) {
      mapConnectError(err);
    }
  }
}
