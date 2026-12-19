import { EnactrError } from "./error-base.js";

const UTF8_ENCODER = new TextEncoder();
const UTF8_DECODER_FATAL = new TextDecoder("utf-8", { fatal: true });

const METADATA_KEY_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;
const MAX_METADATA_KEY_LEN = 255;
const MAX_METADATA_VALUE_BYTES = 32 * 1024;
const MAX_SECRET_VALUE_BYTES = 64 * 1024;
const MAX_VARIABLE_VALUE_BYTES = 64 * 1024;

export function validateMetadataKey(key: string): void {
  if (key.length === 0 || key.length > MAX_METADATA_KEY_LEN || !METADATA_KEY_PATTERN.test(key)) {
    throw new EnactrError(
      "invalid_argument",
      `Metadata key must be 1..${MAX_METADATA_KEY_LEN} characters matching ^[A-Za-z0-9][A-Za-z0-9._-]*$`,
    );
  }
}

export function validateMetadataValue(value: string): void {
  const bytes = UTF8_ENCODER.encode(value).byteLength;
  if (bytes > MAX_METADATA_VALUE_BYTES) {
    throw new EnactrError(
      "invalid_argument",
      `Metadata value exceeds maximum of ${MAX_METADATA_VALUE_BYTES} UTF-8 bytes`,
    );
  }
}

/** Validates a secret payload and returns UTF-8 bytes without ever leaking the value in error messages. */
export function validateAndEncodeSecretValue(value: string | Uint8Array): Uint8Array {
  let bytes: Uint8Array;
  if (typeof value === "string") {
    bytes = UTF8_ENCODER.encode(value);
  } else {
    try {
      UTF8_DECODER_FATAL.decode(value);
    } catch {
      throw new EnactrError("invalid_argument", "Secret value must be valid UTF-8");
    }
    bytes = value;
  }

  if (bytes.byteLength === 0) {
    throw new EnactrError("invalid_argument", "Secret value must not be empty");
  }
  if (bytes.byteLength > MAX_SECRET_VALUE_BYTES) {
    throw new EnactrError(
      "invalid_argument",
      `Secret value exceeds maximum of ${MAX_SECRET_VALUE_BYTES} UTF-8 bytes`,
    );
  }
  return bytes;
}

export function validateFlowRef(flowRef: string): void {
  if (!flowRef || !flowRef.trim()) {
    throw new EnactrError("invalid_argument", "flowRef must not be empty");
  }
}

export function validateRunNumber(runNumber: number): void {
  if (!Number.isInteger(runNumber) || runNumber < 1) {
    throw new EnactrError("invalid_argument", "runNumber must be a positive integer");
  }
}

export function validateVariableValue(value: string): void {
  const bytes = UTF8_ENCODER.encode(value).byteLength;
  if (bytes > MAX_VARIABLE_VALUE_BYTES) {
    throw new EnactrError(
      "invalid_argument",
      `Variable value exceeds maximum of ${MAX_VARIABLE_VALUE_BYTES} UTF-8 bytes`,
    );
  }
}
