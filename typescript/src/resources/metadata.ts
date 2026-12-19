import type { Client } from "@connectrpc/connect";
import { EnactrError, mapConnectError } from "../errors.js";
import type { MetadataService } from "../generated/enactr/v1/metadata_pb.js";
import { mapMetadata } from "../mappers.js";
import { toConnectCallOptions, type CallOptions, type Metadata } from "../types.js";
import { validateFlowRef, validateMetadataKey } from "../validation.js";

export interface MetadataScopeOptions {
  scope?: string;
}

export class MetadataResource {
  readonly #rpc: Client<typeof MetadataService>;

  constructor(rpc: Client<typeof MetadataService>) {
    this.#rpc = rpc;
  }

  async get(
    flowRef: string,
    key: string,
    scopeOpts?: MetadataScopeOptions,
    opts?: CallOptions,
  ): Promise<Metadata> {
    validateFlowRef(flowRef);
    validateMetadataKey(key);
    try {
      const res = await this.#rpc.getMetadata(
        {
          flowRef,
          key,
          ...(scopeOpts?.scope !== undefined ? { scope: scopeOpts.scope } : {}),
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

  async list(
    flowRef: string,
    scopeOpts?: MetadataScopeOptions,
    opts?: CallOptions,
  ): Promise<Metadata[]> {
    validateFlowRef(flowRef);
    try {
      const res = await this.#rpc.listMetadata(
        {
          flowRef,
          ...(scopeOpts?.scope !== undefined ? { scope: scopeOpts.scope } : {}),
        },
        toConnectCallOptions(opts),
      );
      return res.metadata.map(mapMetadata);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async delete(
    flowRef: string,
    key: string,
    scopeOpts?: MetadataScopeOptions,
    opts?: CallOptions,
  ): Promise<void> {
    validateFlowRef(flowRef);
    validateMetadataKey(key);
    try {
      await this.#rpc.deleteMetadata(
        {
          flowRef,
          key,
          ...(scopeOpts?.scope !== undefined ? { scope: scopeOpts.scope } : {}),
        },
        toConnectCallOptions(opts),
      );
    } catch (err) {
      mapConnectError(err);
    }
  }
}
