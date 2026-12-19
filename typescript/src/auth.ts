import { EnactrError, isAbortError } from "./error-base.js";

export const SDK_USER_AGENT = "enactr-sdk-typescript/0.1.0";

const INSPECT_CUSTOM = Symbol.for("nodejs.util.inspect.custom");
const LOOPBACK_HOSTS = new Set(["localhost", "127.0.0.1", "[::1]", "::1"]);
const RETRYABLE_HTTP_STATUSES = new Set([429, 502, 503, 504]);
const TOKEN_EXCHANGE_MAX_ATTEMPTS = 3;
const DEFAULT_TOKEN_EXCHANGE_TIMEOUT_MS = 30_000;
const BACKOFF_BASE_MS = 250;
const BACKOFF_CAP_MS = 2_000;

export interface TokenSnapshot {
  readonly token: string;
  readonly generation: number;
}

export interface TokenManagerOptions {
  readonly serverUrl: string;
  readonly apiToken: string;
  readonly timeoutMs?: number;
  readonly fetchFn?: typeof fetch;
  readonly now?: () => number;
  readonly sleep?: (ms: number, signal?: AbortSignal) => Promise<void>;
  readonly random?: () => number;
}

export function validateServerUrl(rawUrl: string | undefined, allowInsecureHttp = false): string {
  const trimmed = rawUrl?.trim();
  if (!trimmed) {
    throw new EnactrError("config", "ENACTR_SERVER_URL (or serverUrl option) is required");
  }
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    throw new EnactrError("config", `Invalid serverUrl: ${trimmed}`);
  }
  if (parsed.protocol !== "https:" && parsed.protocol !== "http:") {
    throw new EnactrError("config", `Unsupported serverUrl scheme: ${parsed.protocol}`);
  }
  if (parsed.protocol === "http:" && !allowInsecureHttp && !LOOPBACK_HOSTS.has(parsed.hostname.toLowerCase())) {
    throw new EnactrError(
      "config",
      `Refusing plaintext http:// for non-loopback host "${parsed.hostname}"; pass allowInsecureHttp: true to override`,
    );
  }
  return trimmed.replace(/\/+$/, "");
}

export function assertNoDualEnvTokens(env: Record<string, string | undefined>): void {
  const hasApiToken = Boolean(env["ENACTR_TOKEN"]?.trim());
  const hasActionToken = Boolean(env["ENACTR_ACTION_TOKEN"]?.trim());
  if (hasApiToken && hasActionToken) {
    throw new EnactrError(
      "config",
      "Both ENACTR_TOKEN and ENACTR_ACTION_TOKEN are set; they are mutually exclusive. Inside action pods, pass an explicit apiToken from a distinct secret (e.g. OPS_API_TOKEN) to createEnactrClient().",
    );
  }
}

export function parseRetryAfterMs(headerValue: string | null, nowMs: number): number | undefined {
  if (!headerValue) {
    return undefined;
  }
  const trimmed = headerValue.trim();
  const seconds = Number(trimmed);
  if (Number.isFinite(seconds) && seconds >= 0) {
    return Math.round(seconds * 1000);
  }
  const dateMs = Date.parse(trimmed);
  if (Number.isFinite(dateMs)) {
    return Math.max(0, dateMs - nowMs);
  }
  return undefined;
}

export function sleepWithSignal(ms: number, signal?: AbortSignal): Promise<void> {
  if (signal?.aborted) {
    return Promise.reject(signal.reason ?? new DOMException("The operation was aborted.", "AbortError"));
  }
  if (ms <= 0) {
    return Promise.resolve();
  }
  return new Promise<void>((resolve, reject) => {
    const onAbort = () => {
      clearTimeout(timer);
      reject(signal?.reason ?? new DOMException("The operation was aborted.", "AbortError"));
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", onAbort);
      resolve();
    }, ms);
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}

function awaitWithSignal<T>(promise: Promise<T>, signal?: AbortSignal): Promise<T> {
  if (!signal) {
    return promise;
  }
  if (signal.aborted) {
    return Promise.reject(signal.reason ?? new DOMException("The operation was aborted.", "AbortError"));
  }
  return new Promise<T>((resolve, reject) => {
    const onAbort = () => {
      reject(signal.reason ?? new DOMException("The operation was aborted.", "AbortError"));
    };
    signal.addEventListener("abort", onAbort, { once: true });
    promise.then(
      (val) => {
        signal.removeEventListener("abort", onAbort);
        resolve(val);
      },
      (err: unknown) => {
        signal.removeEventListener("abort", onAbort);
        reject(err);
      },
    );
  });
}

/**
 * Singleflight token manager exchanging a raw workspace API token via `POST /auth/token`
 * into a 15-minute ES256 JWT cached in memory, proactively refreshed at T - 120s.
 */
export class TokenManager {
  readonly #serverUrl: string;
  readonly #apiToken: string;
  readonly #timeoutMs: number;
  readonly #fetchFn: typeof fetch;
  readonly #now: () => number;
  readonly #sleep: (ms: number, signal?: AbortSignal) => Promise<void>;
  readonly #random: () => number;

  #cachedToken: string | null = null;
  #generation = 0;
  #refreshAtMs = 0;
  #inFlight: Promise<TokenSnapshot> | null = null;

  constructor(options: TokenManagerOptions) {
    const token = options.apiToken.trim();
    if (!token) {
      throw new EnactrError("config", "ENACTR_TOKEN (or apiToken option) is required");
    }
    this.#serverUrl = options.serverUrl;
    this.#apiToken = token;
    this.#timeoutMs =
      options.timeoutMs !== undefined && options.timeoutMs > 0
        ? options.timeoutMs
        : DEFAULT_TOKEN_EXCHANGE_TIMEOUT_MS;
    this.#fetchFn = options.fetchFn ?? globalThis.fetch;
    this.#now = options.now ?? Date.now;
    this.#sleep = options.sleep ?? sleepWithSignal;
    this.#random = options.random ?? Math.random;
  }

  async getToken(signal?: AbortSignal): Promise<TokenSnapshot> {
    signal?.throwIfAborted();
    if (this.#cachedToken !== null && this.#now() < this.#refreshAtMs) {
      return { token: this.#cachedToken, generation: this.#generation };
    }
    return this.#coalescedRefresh(this.#generation, false, signal);
  }

  async forceRefresh(failedGeneration: number, signal?: AbortSignal): Promise<TokenSnapshot> {
    signal?.throwIfAborted();
    if (
      this.#inFlight === null &&
      this.#generation > failedGeneration &&
      this.#cachedToken !== null &&
      this.#now() < this.#refreshAtMs
    ) {
      return { token: this.#cachedToken, generation: this.#generation };
    }
    return this.#coalescedRefresh(failedGeneration, true, signal);
  }

  async #coalescedRefresh(
    observedGeneration: number,
    forced: boolean,
    signal?: AbortSignal,
  ): Promise<TokenSnapshot> {
    signal?.throwIfAborted();
    if (this.#inFlight !== null) {
      return awaitWithSignal(this.#inFlight, signal);
    }
    if (!forced && this.#cachedToken !== null && this.#now() < this.#refreshAtMs) {
      return { token: this.#cachedToken, generation: this.#generation };
    }
    if (forced && this.#generation > observedGeneration && this.#cachedToken !== null && this.#now() < this.#refreshAtMs) {
      return { token: this.#cachedToken, generation: this.#generation };
    }

    const exchange = this.#exchangeWithRetry().finally(() => {
      if (this.#inFlight === exchange) {
        this.#inFlight = null;
      }
    });
    // Prevent UnhandledPromiseRejection if all waiting callers abort before exchange settles.
    exchange.catch(() => {});
    this.#inFlight = exchange;
    return awaitWithSignal(exchange, signal);
  }

  async #exchangeWithRetry(): Promise<TokenSnapshot> {
    const url = `${this.#serverUrl}/auth/token`;
    const deadlineMs = this.#now() + this.#timeoutMs;
    let lastError: unknown;

    for (let attempt = 0; attempt < TOKEN_EXCHANGE_MAX_ATTEMPTS; attempt++) {
      const remainingBeforeAttemptMs = deadlineMs - this.#now();
      if (remainingBeforeAttemptMs <= 0) {
        throw lastError instanceof Error
          ? lastError
          : new EnactrError("unavailable", "Token exchange timed out");
      }

      const attemptController = new AbortController();
      let timedOut = false;
      const timer = setTimeout(() => {
        timedOut = true;
        attemptController.abort(new DOMException("Token exchange timed out", "TimeoutError"));
      }, remainingBeforeAttemptMs);

      let response: Response;
      let payload: { access_token?: unknown; expires_in?: unknown } | undefined;
      try {
        try {
          response = await this.#fetchFn(url, {
            method: "POST",
            headers: {
              "Content-Type": "application/json",
              "User-Agent": SDK_USER_AGENT,
            },
            body: JSON.stringify({ token: this.#apiToken }),
            signal: attemptController.signal,
          });
        } catch (err) {
          if (timedOut) {
            throw new EnactrError("unavailable", "Token exchange timed out", { cause: err });
          }
          if (isAbortError(err)) {
            throw err;
          }
          lastError = err;
          if (attempt + 1 < TOKEN_EXCHANGE_MAX_ATTEMPTS) {
            const remainingMs = deadlineMs - this.#now();
            if (remainingMs <= 0) {
              throw new EnactrError("unavailable", "Token exchange network error", { cause: err });
            }
            const cap = Math.min(BACKOFF_CAP_MS, BACKOFF_BASE_MS * 2 ** attempt);
            const delay = Math.min(Math.round(this.#random() * cap), remainingMs);
            clearTimeout(timer);
            await this.#sleep(delay);
            continue;
          }
          throw new EnactrError("unavailable", "Token exchange network error", { cause: err });
        }

        if (response.status === 401) {
          response.body?.cancel().catch(() => {});
          throw new EnactrError("unauthenticated", "API token rejected by /auth/token (HTTP 401)");
        }
        if (response.status === 403) {
          response.body?.cancel().catch(() => {});
          throw new EnactrError("permission_denied", "API token forbidden by /auth/token (HTTP 403)");
        }

        if (RETRYABLE_HTTP_STATUSES.has(response.status)) {
          const retryAfterHeader = response.headers.get("retry-after");
          response.body?.cancel().catch(() => {});
          const errorCode = response.status === 429 ? "resource_exhausted" : "unavailable";
          lastError = new EnactrError(errorCode, `Token exchange failed with HTTP ${response.status}`);
          if (attempt + 1 < TOKEN_EXCHANGE_MAX_ATTEMPTS) {
            const nowMs = this.#now();
            const remainingMs = deadlineMs - nowMs;
            if (remainingMs <= 0) {
              throw lastError;
            }
            const retryAfter = parseRetryAfterMs(retryAfterHeader, nowMs);
            const cap = Math.min(BACKOFF_CAP_MS, BACKOFF_BASE_MS * 2 ** attempt);
            const rawDelay = retryAfter !== undefined ? retryAfter : Math.round(this.#random() * cap);
            const delay = Math.min(rawDelay, remainingMs);
            clearTimeout(timer);
            await this.#sleep(delay);
            continue;
          }
          throw lastError;
        }

        if (!response.ok) {
          response.body?.cancel().catch(() => {});
          throw new EnactrError("unknown", `Token exchange failed with unexpected HTTP ${response.status}`);
        }

        try {
          payload = (await response.json()) as { access_token?: unknown; expires_in?: unknown };
        } catch (err) {
          if (timedOut) {
            throw new EnactrError("unavailable", "Token exchange timed out", { cause: err });
          }
          throw new EnactrError("unknown", "Invalid JSON returned by /auth/token", { cause: err });
        }
      } finally {
        clearTimeout(timer);
      }

      if (!payload || typeof payload.access_token !== "string" || payload.access_token.length === 0) {
        throw new EnactrError("unknown", "Missing access_token in /auth/token response");
      }
      const expiresIn =
        typeof payload.expires_in === "number" && Number.isFinite(payload.expires_in) && payload.expires_in > 0
          ? payload.expires_in
          : 900;
      const obtainedAtMs = this.#now();
      const proactiveLeadSec = Math.max(expiresIn - 120, Math.floor(expiresIn / 2));

      this.#cachedToken = payload.access_token;
      this.#generation += 1;
      this.#refreshAtMs = obtainedAtMs + proactiveLeadSec * 1000;
      return { token: this.#cachedToken, generation: this.#generation };
    }

    throw lastError instanceof Error
      ? lastError
      : new EnactrError("unavailable", "Token exchange failed after retries");
  }

  toString(): string {
    return `TokenManager(serverUrl=${this.#serverUrl}, token=[REDACTED], generation=${this.#generation})`;
  }

  toJSON(): Record<string, unknown> {
    return {
      serverUrl: this.#serverUrl,
      token: "[REDACTED]",
      generation: this.#generation,
    };
  }

  [INSPECT_CUSTOM](): string {
    return this.toString();
  }
}
