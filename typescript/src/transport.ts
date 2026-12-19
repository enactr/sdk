import { Code, ConnectError, type Interceptor, type Transport } from "@connectrpc/connect";
import { createConnectTransport } from "@connectrpc/connect-web";
import {
  parseRetryAfterMs,
  SDK_USER_AGENT,
  sleepWithSignal,
  type TokenManager,
} from "./auth.js";
import { isAbortError } from "./error-base.js";

const DEFAULT_TIMEOUT_MS = 30_000;
const RPC_MAX_ATTEMPTS = 3;
const RPC_BACKOFF_BASE_MS = 250;
const RPC_BACKOFF_CAP_MS = 2_000;

/**
 * Strict allowlist of idempotent read-only public unary procedures eligible for automatic retry.
 * Mutations MUST NEVER be added here.
 */
export const RETRYABLE_READ_PROCEDURES: ReadonlySet<string> = new Set([
  "/enactr.v1.FlowService/GetFlow",
  "/enactr.v1.FlowService/ListFlows",
  "/enactr.v1.FlowService/GetFlowSource",
  "/enactr.v1.RunService/GetRun",
  "/enactr.v1.RunService/ListRuns",
  "/enactr.v1.RunService/GetDispatchInputs",
  "/enactr.v1.RunService/GetMetaData",
  "/enactr.v1.MetadataService/GetMetadata",
  "/enactr.v1.MetadataService/ListMetadata",
  "/enactr.v1.SecretService/ListSecrets",
  "/enactr.v1.SecretService/ListSecretEvents",
  "/enactr.v1.VariableService/GetVariable",
  "/enactr.v1.VariableService/ListVariables",
]);

export type AuthProvider =
  | { readonly kind: "token_manager"; readonly tokenManager: TokenManager }
  | { readonly kind: "direct_bearer"; readonly bearerToken: string };

export interface CreateTransportOptions {
  readonly serverUrl: string;
  readonly auth: AuthProvider;
  readonly workspace?: string;
  readonly timeoutMs?: number;
  readonly fetchFn?: typeof fetch;
  readonly now?: () => number;
  readonly sleep?: (ms: number, signal?: AbortSignal) => Promise<void>;
  readonly random?: () => number;
}

function isRetryableRpcError(err: unknown, retryAfterMs: number | undefined): boolean {
  if (isAbortError(err)) {
    return false;
  }
  if (err instanceof ConnectError) {
    if (err.code === Code.Unavailable) {
      return true;
    }
    if (err.code === Code.ResourceExhausted && retryAfterMs !== undefined) {
      return true;
    }
    // Network/reset errors surfaced through fetch often arrive wrapped with a TypeError cause.
    if (err.code === Code.Unknown && err.cause instanceof TypeError) {
      return true;
    }
    return false;
  }
  return err instanceof TypeError;
}

function extractRetryAfterMs(err: unknown, nowMs: number): number | undefined {
  if (err instanceof ConnectError) {
    const val = err.metadata.get("retry-after");
    return parseRetryAfterMs(val, nowMs);
  }
  return undefined;
}

function createAuthInterceptor(auth: AuthProvider, workspace?: string): Interceptor {
  const trimmedWorkspace = workspace?.trim();
  return (next) => async (req) => {
    if (trimmedWorkspace) {
      req.header.set("enactr-workspace", trimmedWorkspace);
    }
    if (!req.header.has("User-Agent")) {
      req.header.set("User-Agent", SDK_USER_AGENT);
    }

    if (auth.kind === "direct_bearer") {
      req.header.set("Authorization", `Bearer ${auth.bearerToken}`);
      return await next(req);
    }

    const snap = await auth.tokenManager.getToken(req.signal);
    req.header.set("Authorization", `Bearer ${snap.token}`);

    try {
      return await next(req);
    } catch (err) {
      if (err instanceof ConnectError && err.code === Code.Unauthenticated) {
        const refreshed = await auth.tokenManager.forceRefresh(snap.generation, req.signal);
        req.header.set("Authorization", `Bearer ${refreshed.token}`);
        return await next(req);
      }
      throw err;
    }
  };
}

function createReadRetryInterceptor(
  now: () => number,
  sleep: (ms: number, signal?: AbortSignal) => Promise<void>,
  random: () => number,
  defaultTimeoutMs: number,
): Interceptor {
  return (next) => async (req) => {
    const procedure = `/${req.service.typeName}/${req.method.name}`;
    if (!RETRYABLE_READ_PROCEDURES.has(procedure)) {
      return await next(req);
    }

    const startMs = now();
    const headerTimeout = Number(req.header.get("connect-timeout-ms"));
    const requestTimeoutMs =
      Number.isFinite(headerTimeout) && headerTimeout > 0 ? headerTimeout : defaultTimeoutMs;
    const deadlineMs = requestTimeoutMs > 0 ? startMs + requestTimeoutMs : undefined;

    let lastError: unknown;
    for (let attempt = 0; attempt < RPC_MAX_ATTEMPTS; attempt++) {
      try {
        return await next(req);
      } catch (err) {
        lastError = err;
        const nowMs = now();
        const retryAfter = extractRetryAfterMs(err, nowMs);
        if (!isRetryableRpcError(err, retryAfter) || attempt + 1 >= RPC_MAX_ATTEMPTS) {
          throw err;
        }
        const cap = Math.min(RPC_BACKOFF_CAP_MS, RPC_BACKOFF_BASE_MS * 2 ** attempt);
        let delayMs = retryAfter !== undefined ? retryAfter : Math.round(random() * cap);
        if (deadlineMs !== undefined) {
          const remainingMs = deadlineMs - nowMs;
          if (remainingMs <= 0) {
            throw err;
          }
          delayMs = Math.min(delayMs, remainingMs);
        }
        await sleep(delayMs, req.signal);
      }
    }
    throw lastError;
  };
}

export function createEnactrTransport(options: CreateTransportOptions): Transport {
  const now = options.now ?? Date.now;
  const sleep = options.sleep ?? sleepWithSignal;
  const random = options.random ?? Math.random;
  const defaultTimeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;

  return createConnectTransport({
    baseUrl: options.serverUrl,
    useBinaryFormat: true,
    defaultTimeoutMs,
    fetch: options.fetchFn,
    interceptors: [
      createReadRetryInterceptor(now, sleep, random, defaultTimeoutMs),
      createAuthInterceptor(options.auth, options.workspace),
    ],
  });
}
