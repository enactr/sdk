import type { Client } from "@connectrpc/connect";
import { EnactrError, mapConnectError } from "../errors.js";
import type { VariableService } from "../generated/enactr/v1/variable_pb.js";
import { mapVariable } from "../mappers.js";
import {
  toConnectCallOptions,
  type CallOptions,
  type WorkspaceVariable,
} from "../types.js";
import { validateVariableValue } from "../validation.js";

export class VariablesResource {
  readonly #rpc: Client<typeof VariableService>;

  constructor(rpc: Client<typeof VariableService>) {
    this.#rpc = rpc;
  }

  async put(name: string, value: string, opts?: CallOptions): Promise<WorkspaceVariable> {
    validateVariableValue(value);
    try {
      const res = await this.#rpc.putVariable({ name, value }, toConnectCallOptions(opts));
      if (!res.variable) {
        throw new EnactrError("unknown", "PutVariable response missing variable");
      }
      return mapVariable(res.variable);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async get(name: string, opts?: CallOptions): Promise<WorkspaceVariable> {
    try {
      const res = await this.#rpc.getVariable({ name }, toConnectCallOptions(opts));
      if (!res.variable) {
        throw new EnactrError("not_found", `Variable not found: ${name}`);
      }
      return mapVariable(res.variable);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async list(opts?: CallOptions): Promise<WorkspaceVariable[]> {
    try {
      const res = await this.#rpc.listVariables({}, toConnectCallOptions(opts));
      return res.variables.map(mapVariable);
    } catch (err) {
      mapConnectError(err);
    }
  }

  async delete(name: string, opts?: CallOptions): Promise<void> {
    try {
      await this.#rpc.deleteVariable({ name }, toConnectCallOptions(opts));
    } catch (err) {
      mapConnectError(err);
    }
  }
}
