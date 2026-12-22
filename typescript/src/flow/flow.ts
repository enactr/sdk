import type { Action } from "./actions.js";
import { flowToJson, flowToYaml } from "./serialize.js";
import type {
  CheckoutConfig,
  InputSpec,
  MetadataImport,
  NotifyRule,
  Permissions,
  ResourceSpec,
  StorageConfig,
  Triggers,
} from "./types.js";
import { validateFlowDefinition } from "./validate.js";

export interface FlowDefinition {
  name?: string;
  on?: Triggers;
  inputs?: Readonly<Record<string, InputSpec>>;
  uses?: string;
  env?: Readonly<Record<string, string>>;
  agents?: Readonly<Record<string, string>>;
  secrets?: Readonly<Record<string, string>>;
  variables?: Readonly<Record<string, string>>;
  storage?: StorageConfig;
  cache?: boolean;
  resources?: Readonly<Record<string, ResourceSpec>>;
  metadata?: Readonly<Record<string, MetadataImport>>;
  concurrency?: number;
  notify?: readonly NotifyRule[];
  checkout?: CheckoutConfig;
  permissions?: Permissions;
  actions: readonly Action[];
}

export class Flow {
  readonly #definition: Omit<FlowDefinition, "actions"> & { actions: Action[] };

  constructor(def: FlowDefinition) {
    this.#definition = {
      ...def,
      actions: [...def.actions],
    };
  }

  add(...actions: Action[]): this {
    this.#definition.actions.push(...actions);
    return this;
  }

  validate(): void {
    validateFlowDefinition(this.#definition);
  }

  toYaml(): string {
    this.validate();
    return flowToYaml(this.#definition);
  }

  toJson(pretty = false): string {
    this.validate();
    return flowToJson(this.#definition, pretty);
  }
}
