import { Code, ConnectError } from "@connectrpc/connect";
import { EnactrError, isAbortError, type EnactrErrorCode } from "./error-base.js";

export {
  EnactrError,
  isAbortError,
  isEnactrError,
  redactSensitiveText,
  sanitizeErrorDetails,
  type EnactrErrorCode,
} from "./error-base.js";

function connectCodeToEnactrCode(code: Code): EnactrErrorCode {
  switch (code) {
    case Code.Unauthenticated:
      return "unauthenticated";
    case Code.PermissionDenied:
      return "permission_denied";
    case Code.NotFound:
      return "not_found";
    case Code.FailedPrecondition:
      return "failed_precondition";
    case Code.InvalidArgument:
      return "invalid_argument";
    case Code.ResourceExhausted:
      return "resource_exhausted";
    case Code.Unavailable:
    case Code.DeadlineExceeded:
      return "unavailable";
    default:
      return "unknown";
  }
}

/** Maps a Connect or transport error into an EnactrError while preserving native AbortError. */
export function mapConnectError(err: unknown): never {
  if (err instanceof EnactrError) {
    throw err;
  }
  if (isAbortError(err)) {
    throw err;
  }
  if (err instanceof ConnectError) {
    if (err.cause instanceof EnactrError) {
      throw err.cause;
    }
    if (err.code === Code.Canceled) {
      if (isAbortError(err.cause)) {
        throw err.cause;
      }
      if (!err.isWireError) {
        throw new DOMException(err.rawMessage || "The operation was aborted.", "AbortError");
      }
    }
    const code = connectCodeToEnactrCode(err.code);
    throw new EnactrError(code, err.rawMessage || err.message, {
      details: err.details.length > 0 ? { connectCode: err.code } : undefined,
      cause: err,
    });
  }
  if (err instanceof Error) {
    throw new EnactrError("unknown", err.message, { cause: err });
  }
  throw new EnactrError("unknown", String(err));
}
