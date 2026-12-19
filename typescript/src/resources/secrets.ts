import type { Client } from "@connectrpc/connect";
import { EnactrError, mapConnectError } from "../errors.js";
import type { SecretService } from "../generated/enactr/v1/secret_pb.js";
import { mapSecret, mapSecretEvent } from "../mappers.js";
import {
  toConnectCallOptions,
  type CallOptions,
  type WorkspaceSecret,
  type WorkspaceSecretEvent,
} from "../types.js";
import { validateAndEncodeSecretValue } from "../validation.js";

const DEFAULT_EVENTS_PAGE_SIZE = 50;
const MAX_EVENTS_PAGE_SIZE = 200;

export interface IterateSecretEventsParams {
  name?: string;
  pageSize?: number;
}

export class SecretsResource {
  readonly #rpc: Client<typeof SecretService>;

  constructor(rpc: Client<typeof SecretService>) {
    this.#rpc = rpc;
  }

  async put(name: string, value: string | Uint8Array, opts?: CallOptions): Promise<WorkspaceSecret> {
    const bytes = validateAndEncodeSecretValue(value);
    try {
      const res = await this.#rpc.putSecret({ name, value: bytes }, toConnectCallOptions(opts));
      if (!res.secret) {
        throw new EnactrError("unknown", "PutSecret response missing secret");
      }
      return mapSecret(res.secret);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async list(opts?: CallOptions): Promise<WorkspaceSecret[]> {
    try {
      const res = await this.#rpc.listSecrets({}, toConnectCallOptions(opts));
      return res.secrets.map(mapSecret);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async delete(name: string, opts?: CallOptions): Promise<void> {
    try {
      await this.#rpc.deleteSecret({ name }, toConnectCallOptions(opts));
    } catch (err) {
      mapConnectError(err);
    }
  }

  async *iterateEvents(
    params?: IterateSecretEventsParams,
    opts?: CallOptions,
  ): AsyncIterable<WorkspaceSecretEvent> {
    const rawPageSize = params?.pageSize;
    const requested =
      rawPageSize !== undefined && Number.isFinite(rawPageSize) && Math.trunc(rawPageSize) > 0
        ? Math.trunc(rawPageSize)
        : DEFAULT_EVENTS_PAGE_SIZE;
    const limit = Math.max(1, Math.min(MAX_EVENTS_PAGE_SIZE, requested));
    let beforeId = 0n;

    while (true) {
      opts?.signal?.throwIfAborted();
      let events: WorkspaceSecretEvent[];
      try {
        const res = await this.#rpc.listSecretEvents(
          {
            name: params?.name ?? "",
            limit,
            beforeId,
          },
          toConnectCallOptions(opts),
        );
        events = res.events.map(mapSecretEvent);
      } catch (err) {
        mapConnectError(err);
      }

      if (events.length === 0) {
        return;
      }
      for (const ev of events) {
        yield ev;
      }
      if (events.length < limit) {
        return;
      }
      const lastId = events[events.length - 1]!.id;
      if (lastId <= 0n || (beforeId > 0n && lastId >= beforeId)) {
        return;
      }
      beforeId = lastId;
    }
  }
}
