const INSPECT_CUSTOM = Symbol.for("nodejs.util.inspect.custom");

const SENSITIVE_KEYS = new Set([
  "token",
  "apitoken",
  "api_token",
  "accesstoken",
  "access_token",
  "actiontoken",
  "action_token",
  "authorization",
  "password",
  "secret",
  "secretvalue",
  "secret_value",
]);

export type EnactrErrorCode =
  | "config"
  | "unauthenticated"
  | "permission_denied"
  | "not_found"
  | "failed_precondition"
  | "invalid_argument"
  | "resource_exhausted"
  | "unavailable"
  | "flow_validation"
  | "unknown";

/** Redacts JWTs and Bearer credentials from log/error strings. */
export function redactSensitiveText(input: string): string {
  return input
    .replace(/\bBearer\s+[A-Za-z0-9._~+/=-]+/gi, "Bearer [REDACTED]")
    .replace(/\beyJ[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+(?![A-Za-z0-9_-])/g, "[REDACTED_JWT]")
    .replace(/\ben_api_[A-Za-z0-9_-]+(?![A-Za-z0-9_-])/g, "[REDACTED_TOKEN]");
}

function sanitizeErrorDetailsInner(value: unknown, depth: number, seen: WeakSet<object>): unknown {
  if (value === null || value === undefined) {
    return value;
  }
  if (depth > 6) {
    return "[TRUNCATED]";
  }
  if (typeof value === "string") {
    return redactSensitiveText(value);
  }
  if (value instanceof Uint8Array) {
    return `[REDACTED_BYTES length=${value.byteLength}]`;
  }
  if (Array.isArray(value)) {
    if (seen.has(value)) {
      return "[CIRCULAR]";
    }
    seen.add(value);
    try {
      return value.map((item) => sanitizeErrorDetailsInner(item, depth + 1, seen));
    } finally {
      seen.delete(value);
    }
  }
  if (typeof value === "object") {
    if (seen.has(value)) {
      return "[CIRCULAR]";
    }
    seen.add(value);
    try {
      const out: Record<string, unknown> = {};
      for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
        if (SENSITIVE_KEYS.has(k.toLowerCase())) {
          out[k] = "[REDACTED]";
        } else {
          out[k] = sanitizeErrorDetailsInner(v, depth + 1, seen);
        }
      }
      return out;
    } finally {
      seen.delete(value);
    }
  }
  return value;
}

/** Recursively redacts sensitive keys and raw binary payloads from error details. */
export function sanitizeErrorDetails(value: unknown, depth = 0): unknown {
  return sanitizeErrorDetailsInner(value, depth, new WeakSet<object>());
}

export class EnactrError extends Error {
  readonly code: EnactrErrorCode;
  readonly details?: unknown;

  constructor(code: EnactrErrorCode, message: string, options?: { details?: unknown; cause?: unknown }) {
    super(redactSensitiveText(message), options?.cause !== undefined ? { cause: options.cause } : undefined);
    this.name = "EnactrError";
    this.code = code;
    if (options?.details !== undefined) {
      this.details = sanitizeErrorDetails(options.details);
    }
    Object.setPrototypeOf(this, new.target.prototype);
  }

  override toString(): string {
    return `${this.name} [${this.code}]: ${this.message}`;
  }

  toJSON(): Record<string, unknown> {
    return {
      name: this.name,
      code: this.code,
      message: this.message,
      ...(this.details !== undefined ? { details: this.details } : {}),
    };
  }

  [INSPECT_CUSTOM](): string {
    return this.toString();
  }
}

export function isEnactrError(err: unknown, code?: EnactrErrorCode): err is EnactrError {
  if (!(err instanceof EnactrError)) {
    return false;
  }
  return code === undefined || err.code === code;
}

/** Re-throws AbortError directly when an AbortSignal triggered cancellation. */
export function isAbortError(err: unknown): boolean {
  if (!err || typeof err !== "object") {
    return false;
  }
  const name = (err as { name?: unknown }).name;
  return name === "AbortError" || name === "TimeoutError";
}
