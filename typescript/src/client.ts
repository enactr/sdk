import { createClient, type Client, type Transport } from "@connectrpc/connect";
import { assertNoDualEnvTokens, TokenManager, validateServerUrl } from "./auth.js";
import { FlowService } from "./generated/enactr/v1/flow_pb.js";
import { MetadataService } from "./generated/enactr/v1/metadata_pb.js";
import { RunService } from "./generated/enactr/v1/run_pb.js";
import { SecretService } from "./generated/enactr/v1/secret_pb.js";
import { VariableService } from "./generated/enactr/v1/variable_pb.js";
import { FlowsResource } from "./resources/flows.js";
import { MetadataResource } from "./resources/metadata.js";
import { RunsResource, type RunsResourceClock } from "./resources/runs.js";
import { SecretsResource } from "./resources/secrets.js";
import { VariablesResource } from "./resources/variables.js";
import { createEnactrTransport } from "./transport.js";

const INSPECT_CUSTOM = Symbol.for("nodejs.util.inspect.custom");

export interface EnactrClientOptions {
  /** API origin (defaults to process.env.ENACTR_SERVER_URL). */
  serverUrl?: string;
  /** Raw programmatic API token (defaults to process.env.ENACTR_TOKEN). */
  apiToken?: string;
  /** Optional fail-closed workspace guard sent via `enactr-workspace` (defaults to process.env.ENACTR_WORKSPACE). */
  workspace?: string;
  /** Default per-call timeout in milliseconds (default: 30_000). */
  timeoutMs?: number;
  /** Required for non-loopback http:// origins. */
  allowInsecureHttp?: boolean;
  /** Custom Connect transport override (e.g., for testing). */
  transport?: Transport;
  /** Optional custom fetch implementation (defaults to globalThis.fetch). */
  fetch?: typeof fetch;
  /** Optional environment map override (defaults to process.env). */
  env?: Record<string, string | undefined>;
  /** Optional clock override for deterministic backoff/wait testing. */
  clock?: Partial<RunsResourceClock>;
}

export interface EnactrRawClients {
  readonly flow: Client<typeof FlowService>;
  readonly run: Client<typeof RunService>;
  readonly metadata: Client<typeof MetadataService>;
  readonly secret: Client<typeof SecretService>;
  readonly variable: Client<typeof VariableService>;
}

interface ClientMeta {
  readonly serverUrl: string;
  readonly workspace?: string;
  readonly tokenManager?: TokenManager;
  readonly transportForWorkspace?: (workspace?: string) => Transport;
  readonly clock?: Partial<RunsResourceClock>;
  readonly defaultTimeoutMs?: number;
}

function readProcessEnv(): Record<string, string | undefined> {
  return typeof process !== "undefined" && process.env ? process.env : {};
}

export class EnactrClient {
  readonly flows: FlowsResource;
  readonly runs: RunsResource;
  readonly metadata: MetadataResource;
  readonly secrets: SecretsResource;
  readonly variables: VariablesResource;
  readonly raw: EnactrRawClients;
  readonly transport: Transport;

  readonly #meta: ClientMeta;

  constructor(transport: Transport, meta: ClientMeta) {
    this.#meta = meta;
    this.transport = transport;

    const raw: EnactrRawClients = {
      flow: createClient(FlowService, transport),
      run: createClient(RunService, transport),
      metadata: createClient(MetadataService, transport),
      secret: createClient(SecretService, transport),
      variable: createClient(VariableService, transport),
    };
    this.raw = raw;
    this.flows = new FlowsResource(raw.flow);
    this.runs = new RunsResource(raw.run, meta.clock, meta.defaultTimeoutMs);
    this.metadata = new MetadataResource(raw.metadata);
    this.secrets = new SecretsResource(raw.secret);
    this.variables = new VariablesResource(raw.variable);
  }

  /**
   * Returns a new immutable client scoped to `workspace`, sharing the same
   * underlying TokenManager and configuration without mutating this client.
   */
  withWorkspace(workspace?: string): EnactrClient {
    const normalized = workspace?.trim() || undefined;
    const nextTransport = this.#meta.transportForWorkspace
      ? this.#meta.transportForWorkspace(normalized)
      : this.transport;
    return new EnactrClient(nextTransport, {
      ...this.#meta,
      workspace: normalized,
    });
  }

  toString(): string {
    const ws = this.#meta.workspace ? `, workspace=${this.#meta.workspace}` : "";
    const auth = this.#meta.tokenManager ? ", auth=[REDACTED]" : "";
    return `EnactrClient(serverUrl=${this.#meta.serverUrl}${ws}${auth})`;
  }

  toJSON(): Record<string, unknown> {
    return {
      serverUrl: this.#meta.serverUrl,
      ...(this.#meta.workspace ? { workspace: this.#meta.workspace } : {}),
      auth: "[REDACTED]",
    };
  }

  [INSPECT_CUSTOM](): string {
    return this.toString();
  }
}

export function createEnactrClient(options?: EnactrClientOptions): EnactrClient {
  const env = options?.env ?? readProcessEnv();

  if (options?.transport) {
    const serverUrl = options.serverUrl?.trim() || env["ENACTR_SERVER_URL"]?.trim() || "custom-transport";
    const workspace = (options.workspace ?? env["ENACTR_WORKSPACE"])?.trim() || undefined;
    return new EnactrClient(options.transport, {
      serverUrl,
      workspace,
      clock: options.clock,
      defaultTimeoutMs: options.timeoutMs,
    });
  }

  assertNoDualEnvTokens(env);

  const serverUrl = validateServerUrl(
    options?.serverUrl ?? env["ENACTR_SERVER_URL"],
    options?.allowInsecureHttp ?? false,
  );
  const apiToken = options?.apiToken ?? env["ENACTR_TOKEN"] ?? "";
  const workspace = (options?.workspace ?? env["ENACTR_WORKSPACE"])?.trim() || undefined;

  const tokenManager = new TokenManager({
    serverUrl,
    apiToken,
    timeoutMs: options?.timeoutMs,
    fetchFn: options?.fetch,
    now: options?.clock?.now,
    sleep: options?.clock?.sleep,
    random: options?.clock?.random,
  });

  const transportForWorkspace = (ws?: string): Transport =>
    createEnactrTransport({
      serverUrl,
      auth: { kind: "token_manager", tokenManager },
      workspace: ws,
      timeoutMs: options?.timeoutMs,
      fetchFn: options?.fetch,
      now: options?.clock?.now,
      sleep: options?.clock?.sleep,
      random: options?.clock?.random,
    });

  return new EnactrClient(transportForWorkspace(workspace), {
    serverUrl,
    workspace,
    tokenManager,
    transportForWorkspace,
    clock: options?.clock,
    defaultTimeoutMs: options?.timeoutMs,
  });
}
