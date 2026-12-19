import { create, fromBinary, toBinary, type DescMessage, type MessageInitShape, type MessageShape } from "@bufbuild/protobuf";
import { DurationSchema, timestampFromDate } from "@bufbuild/protobuf/wkt";
import { Code, ConnectError } from "@connectrpc/connect";
import { inspect } from "node:util";
import { describe, expect, it } from "vitest";
import {
  createEnactrClient,
  EnactrClient,
  EnactrError,
  isEnactrError,
  TokenManager,
  validateServerUrl,
  type EnactrErrorCode,
} from "../src/index.js";
import { mapConnectError, redactSensitiveText, sanitizeErrorDetails } from "../src/errors.js";
import {
  mapAnnotation,
  mapDispatchInputs,
  mapFlow,
  mapMetadata,
  mapRun,
  mapRunAction,
  mapRunSnapshot,
  mapSecret,
  mapSecretEvent,
  mapVariable,
} from "../src/mappers.js";
import * as proto from "../src/proto.js";
import { validateMetadataValue } from "../src/validation.js";

const RAW_API_TOKEN = "en_api_contract_secret_token_987654321";
const ACTION_JWT = "eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiJhY3QtMSJ9.c2lnbmF0dXJlX3NlY3JldA";
const SECRET_VALUE = "ultra_sensitive_secret_payload_do_not_leak";

function expectEnactrError(fn: () => unknown, code: EnactrErrorCode): EnactrError {
  try {
    fn();
  } catch (err) {
    expect(err).toBeInstanceOf(EnactrError);
    expect(err).toBeInstanceOf(Error);
    expect(isEnactrError(err)).toBe(true);
    expect(isEnactrError(err, code)).toBe(true);
    return err as EnactrError;
  }
  expect.unreachable(`Expected EnactrError("${code}") to be thrown`);
}

async function expectAsyncEnactrError(fn: () => Promise<unknown>, code: EnactrErrorCode): Promise<EnactrError> {
  try {
    await fn();
  } catch (err) {
    expect(err).toBeInstanceOf(EnactrError);
    expect(isEnactrError(err, code)).toBe(true);
    return err as EnactrError;
  }
  expect.unreachable(`Expected async EnactrError("${code}") to be rejected`);
}

function roundTrip<T extends DescMessage>(
  schema: T,
  init: MessageInitShape<T>,
): MessageShape<T> {
  const msg = create(schema, init);
  const bytes = toBinary(schema, msg);
  return fromBinary(schema, bytes);
}

describe("Client construction & URL/TLS validation", () => {
  it("rejects non-loopback http:// unless allowInsecureHttp is true", () => {
    expectEnactrError(
      () => createEnactrClient({ serverUrl: "http://api.enactr.io", apiToken: RAW_API_TOKEN, env: {} }),
      "config",
    );
    expectEnactrError(() => validateServerUrl("http://api.enactr.io"), "config");
    expectEnactrError(() => validateServerUrl("http://192.168.1.10:8080"), "config");

    const allowed = createEnactrClient({
      serverUrl: "http://api.enactr.io",
      apiToken: RAW_API_TOKEN,
      allowInsecureHttp: true,
      env: {},
    });
    expect(allowed).toBeInstanceOf(EnactrClient);
    expect(allowed.toJSON()["serverUrl"]).toBe("http://api.enactr.io");
  });

  it("allows loopback http:// origins and https:// origins and normalizes trailing slashes", () => {
    const validUrls: Array<[string, string]> = [
      ["http://127.0.0.1:8080", "http://127.0.0.1:8080"],
      ["http://127.0.0.1:8080/", "http://127.0.0.1:8080"],
      ["http://localhost:8080///", "http://localhost:8080"],
      ["http://[::1]:8080/", "http://[::1]:8080"],
      ["https://api.enactr.io", "https://api.enactr.io"],
      ["https://api.enactr.io///", "https://api.enactr.io"],
    ];

    for (const [input, normalized] of validUrls) {
      expect(validateServerUrl(input)).toBe(normalized);
      const client = createEnactrClient({ serverUrl: input, apiToken: RAW_API_TOKEN, env: {} });
      expect(client.toJSON()["serverUrl"]).toBe(normalized);
    }
  });

  it("rejects unsupported schemes, empty URLs, and malformed URLs", () => {
    for (const bad of ["ftp://example.com", "ws://localhost:8080", "", "   ", "not-a-url", "://missing-scheme"]) {
      expectEnactrError(() => validateServerUrl(bad), "config");
      expectEnactrError(
        () => createEnactrClient({ serverUrl: bad, apiToken: RAW_API_TOKEN, env: {} }),
        "config",
      );
    }
    expectEnactrError(() => createEnactrClient({ apiToken: RAW_API_TOKEN, env: {} }), "config");
  });
});

describe("Auth config validation & withWorkspace immutability", () => {
  it("rejects missing or blank API tokens", () => {
    expectEnactrError(
      () => createEnactrClient({ serverUrl: "https://api.enactr.io", env: {} }),
      "config",
    );
    expectEnactrError(
      () => createEnactrClient({ serverUrl: "https://api.enactr.io", apiToken: "", env: {} }),
      "config",
    );
    expectEnactrError(
      () => createEnactrClient({ serverUrl: "https://api.enactr.io", apiToken: "   \t\n  ", env: {} }),
      "config",
    );
    expectEnactrError(
      () => new TokenManager({ serverUrl: "https://api.enactr.io", apiToken: "" }),
      "config",
    );
  });

  it("enforces mutual exclusion between ENACTR_TOKEN and ENACTR_ACTION_TOKEN in env", () => {
    const dualEnv = {
      ENACTR_SERVER_URL: "https://api.enactr.io",
      ENACTR_TOKEN: RAW_API_TOKEN,
      ENACTR_ACTION_TOKEN: ACTION_JWT,
    };
    expectEnactrError(() => createEnactrClient({ env: dualEnv }), "config");
    // Unconditional check: passing explicit apiToken must still reject dual env tokens
    expectEnactrError(() => createEnactrClient({ apiToken: RAW_API_TOKEN, env: dualEnv }), "config");

    // Passing an explicit apiToken (e.g., from a separate secret inside an action pod) is permitted when only ENACTR_ACTION_TOKEN is in env.
    const explicit = createEnactrClient({
      serverUrl: "https://api.enactr.io",
      apiToken: RAW_API_TOKEN,
      env: { ENACTR_ACTION_TOKEN: ACTION_JWT },
    });
    expect(explicit).toBeInstanceOf(EnactrClient);
  });

  it("returns a new client from withWorkspace without mutating the original", () => {
    const base = createEnactrClient({
      serverUrl: "https://api.enactr.io",
      apiToken: RAW_API_TOKEN,
      workspace: "ws-alpha",
      env: {},
    });
    const beta = base.withWorkspace("ws-beta");
    const cleared = beta.withWorkspace(undefined);
    const blankCleared = beta.withWorkspace("   ");

    expect(beta).not.toBe(base);
    expect(cleared).not.toBe(beta);
    expect(base.toJSON()["workspace"]).toBe("ws-alpha");
    expect(beta.toJSON()["workspace"]).toBe("ws-beta");
    expect(cleared.toJSON()["workspace"]).toBeUndefined();
    expect(blankCleared.toJSON()["workspace"]).toBeUndefined();
    expect(String(base)).toContain("workspace=ws-alpha");
    expect(String(beta)).toContain("workspace=ws-beta");
    expect(String(cleared)).not.toContain("workspace=");
  });
});

describe("Credential redaction across clients, token managers, and errors", () => {
  it("never leaks raw API token, action token, or secret payloads in string/JSON/inspect outputs", () => {
    const client = createEnactrClient({
      serverUrl: "https://api.enactr.io",
      apiToken: RAW_API_TOKEN,
      workspace: "acme",
      env: {},
    });
    const tm = new TokenManager({
      serverUrl: "https://api.enactr.io",
      apiToken: RAW_API_TOKEN,
    });
    const err = new EnactrError(
      "unauthenticated",
      `Auth failed with Bearer ${ACTION_JWT}, jwt=${ACTION_JWT}, api=${RAW_API_TOKEN}`,
      {
        details: {
          apiToken: RAW_API_TOKEN,
          action_token: ACTION_JWT,
          secretValue: SECRET_VALUE,
          nested: {
            authorization: `Bearer ${ACTION_JWT}`,
            password: SECRET_VALUE,
            rawBytes: new TextEncoder().encode(SECRET_VALUE),
            note: `Bearer ${RAW_API_TOKEN}`,
          },
        },
      },
    );

    const representations = [
      String(client),
      JSON.stringify(client),
      inspect(client),
      String(tm),
      JSON.stringify(tm),
      inspect(tm),
      String(err),
      JSON.stringify(err),
      inspect(err),
      redactSensitiveText(`Bearer ${ACTION_JWT} ${RAW_API_TOKEN}`),
      JSON.stringify(sanitizeErrorDetails({ secret: SECRET_VALUE, token: RAW_API_TOKEN })),
    ];

    for (const out of representations) {
      expect(out).not.toContain(RAW_API_TOKEN);
      expect(out).not.toContain(ACTION_JWT);
      expect(out).not.toContain(SECRET_VALUE);
    }

    expect(String(client)).toContain("[REDACTED]");
    expect(err.message).toContain("Bearer [REDACTED]");
    expect(err.message).toContain("[REDACTED_JWT]");
    expect(err.message).toContain("[REDACTED_TOKEN]");
    const details = err.details as Record<string, unknown>;
    expect(details["apiToken"]).toBe("[REDACTED]");
    expect(details["secretValue"]).toBe("[REDACTED]");
    expect((details["nested"] as Record<string, unknown>)["rawBytes"]).toMatch(/^\[REDACTED_BYTES length=\d+\]$/);
  });
});

describe("Pure local client-side payload validation (zero network)", () => {
  const client = createEnactrClient({
    serverUrl: "https://api.enactr.io",
    apiToken: RAW_API_TOKEN,
    env: {},
  });

  it("rejects empty, invalid UTF-8, and >64 KiB secrets (string & Uint8Array)", async () => {
    await expectAsyncEnactrError(() => client.secrets.put("EMPTY_STR", ""), "invalid_argument");
    await expectAsyncEnactrError(() => client.secrets.put("EMPTY_BYTES", new Uint8Array()), "invalid_argument");
    await expectAsyncEnactrError(
      () => client.secrets.put("BAD_UTF8", new Uint8Array([0xff, 0xfe, 0xfd])),
      "invalid_argument",
    );

    const oversizedStr = "s".repeat(64 * 1024 + 1);
    const errStr = await expectAsyncEnactrError(
      () => client.secrets.put("BIG_STR", oversizedStr),
      "invalid_argument",
    );
    expect(errStr.message).not.toContain("sssss");

    const oversizedBytes = new TextEncoder().encode("b".repeat(64 * 1024 + 1));
    await expectAsyncEnactrError(() => client.secrets.put("BIG_BYTES", oversizedBytes), "invalid_argument");

    // Multi-byte UTF-8: 16_385 4-byte emoji = 65_540 bytes > 65_536 bytes even though string.length < 65_536
    await expectAsyncEnactrError(
      () => client.secrets.put("EMOJI_BIG", "🚀".repeat(16 * 1024 + 1)),
      "invalid_argument",
    );
  });

  it("rejects >64 KiB variables (ASCII and multi-byte UTF-8)", async () => {
    await expectAsyncEnactrError(
      () => client.variables.put("BIG_VAR", "v".repeat(64 * 1024 + 1)),
      "invalid_argument",
    );
    await expectAsyncEnactrError(
      () => client.variables.put("BIG_UTF8_VAR", "é".repeat(32 * 1024 + 1)),
      "invalid_argument",
    );
  });

  it("rejects invalid metadata keys and >32 KiB metadata values", async () => {
    const invalidKeys = ["", "-leading-dash", ".leading.dot", "_leading_under", "has space", "bad/slash", "a".repeat(256)];
    for (const key of invalidKeys) {
      await expectAsyncEnactrError(() => client.metadata.get("enactr://ops/app", key), "invalid_argument");
      await expectAsyncEnactrError(() => client.metadata.delete("enactr://ops/app", key), "invalid_argument");
    }

    expect(() => validateMetadataValue("x".repeat(32 * 1024))).not.toThrow();
    expectEnactrError(() => validateMetadataValue("x".repeat(32 * 1024 + 1)), "invalid_argument");
    expectEnactrError(() => validateMetadataValue("é".repeat(16 * 1024 + 1)), "invalid_argument");
  });

  it("rejects empty/blank flow refs across flows, runs, and metadata resources", async () => {
    for (const badRef of ["", "   "]) {
      await expectAsyncEnactrError(() => client.flows.get(badRef), "invalid_argument");
      await expectAsyncEnactrError(() => client.flows.put(badRef, "actions:\n  - command: echo hi\n"), "invalid_argument");
      await expectAsyncEnactrError(() => client.flows.getSource(badRef), "invalid_argument");
      await expectAsyncEnactrError(() => client.flows.delete(badRef), "invalid_argument");
      await expectAsyncEnactrError(() => client.flows.disable(badRef), "invalid_argument");
      await expectAsyncEnactrError(() => client.flows.enable(badRef), "invalid_argument");

      await expectAsyncEnactrError(() => client.runs.create({ flowRef: badRef }), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.getDispatchInputs(badRef), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.get(badRef, 1), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.wait(badRef, 1), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.cancel(badRef, 1), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.retry(badRef, 1), "invalid_argument");

      await expectAsyncEnactrError(() => client.metadata.get(badRef, "valid.key"), "invalid_argument");
      await expectAsyncEnactrError(() => client.metadata.list(badRef), "invalid_argument");
      await expectAsyncEnactrError(() => client.metadata.delete(badRef, "valid.key"), "invalid_argument");
    }
  });

  it("rejects invalid run numbers (0, negative, float, NaN, Infinity)", async () => {
    for (const badNum of [0, -1, -42, 1.5, Number.NaN, Number.POSITIVE_INFINITY]) {
      await expectAsyncEnactrError(() => client.runs.get("enactr://ops/app", badNum), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.wait("enactr://ops/app", badNum), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.cancel("enactr://ops/app", badNum), "invalid_argument");
      await expectAsyncEnactrError(() => client.runs.retry("enactr://ops/app", badNum), "invalid_argument");
    }
  });
});

describe("Error taxonomy & Connect error code mapping", () => {
  it("supports every EnactrErrorCode, instanceof checks, and cause chaining", () => {
    const allCodes: readonly EnactrErrorCode[] = [
      "config",
      "unauthenticated",
      "permission_denied",
      "not_found",
      "invalid_argument",
      "failed_precondition",
      "resource_exhausted",
      "unavailable",
      "flow_validation",
      "unknown",
    ];
    const rootCause = new Error("root cause");

    for (const code of allCodes) {
      const err = new EnactrError(code, `error for ${code}`, { cause: rootCause, details: { field: "x" } });
      expect(err).toBeInstanceOf(EnactrError);
      expect(err).toBeInstanceOf(Error);
      expect(err.name).toBe("EnactrError");
      expect(err.code).toBe(code);
      expect(err.cause).toBe(rootCause);
      expect(isEnactrError(err)).toBe(true);
      expect(isEnactrError(err, code)).toBe(true);
      expect(isEnactrError(err, code === "unknown" ? "config" : "unknown")).toBe(false);
      expect(String(err)).toBe(`EnactrError [${code}]: error for ${code}`);
      expect(err.toJSON()).toEqual({
        name: "EnactrError",
        code,
        message: `error for ${code}`,
        details: { field: "x" },
      });
    }

    expect(isEnactrError(new Error("plain"))).toBe(false);
    expect(isEnactrError("not an error")).toBe(false);
  });

  it("maps ConnectError codes to EnactrErrorCode and preserves AbortError / nested EnactrError", () => {
    const cases: Array<[Code, EnactrErrorCode]> = [
      [Code.Unauthenticated, "unauthenticated"],
      [Code.PermissionDenied, "permission_denied"],
      [Code.NotFound, "not_found"],
      [Code.FailedPrecondition, "failed_precondition"],
      [Code.InvalidArgument, "invalid_argument"],
      [Code.ResourceExhausted, "resource_exhausted"],
      [Code.Unavailable, "unavailable"],
      [Code.DeadlineExceeded, "unavailable"],
      [Code.Internal, "unknown"],
      [Code.AlreadyExists, "unknown"],
      [Code.Unimplemented, "unknown"],
    ];

    for (const [connectCode, expected] of cases) {
      const connectErr = new ConnectError(`msg-${expected}`, connectCode);
      const mapped = expectEnactrError(() => mapConnectError(connectErr), expected);
      expect(mapped.cause).toBe(connectErr);
      expect(mapped.message).toBe(`msg-${expected}`);
    }

    // Direct EnactrError passes through unchanged
    const original = new EnactrError("config", "keep me");
    const passed = expectEnactrError(() => mapConnectError(original), "config");
    expect(passed).toBe(original);

    // ConnectError wrapping an EnactrError unwraps it
    const wrapped = new ConnectError("outer", Code.Unknown, undefined, undefined, original);
    const unwrapped = expectEnactrError(() => mapConnectError(wrapped), "config");
    expect(unwrapped).toBe(original);

    // AbortError and TimeoutError pass through directly
    const abortErr = new DOMException("aborted", "AbortError");
    expect(() => mapConnectError(abortErr)).toThrow(abortErr);
    const canceledWithAbort = new ConnectError("canceled", Code.Canceled, undefined, undefined, abortErr);
    expect(() => mapConnectError(canceledWithAbort)).toThrow(abortErr);

    // Plain Error & non-Error map to unknown
    const plain = new Error("boom");
    const mappedPlain = expectEnactrError(() => mapConnectError(plain), "unknown");
    expect(mappedPlain.cause).toBe(plain);
    expectEnactrError(() => mapConnectError("raw-string-failure"), "unknown");
  });
});

describe("Protobuf binary round-trips for all 31 public RPC schemas (@enactr/sdk/proto)", () => {
  const ts1 = timestampFromDate(new Date("2026-05-01T12:00:00.000Z"));
  const ts2 = timestampFromDate(new Date("2026-05-01T12:05:00.000Z"));

  const sampleResources = create(proto.ResourcesSchema, { cpu: "2", memory: "4Gi" });
  const sampleDispatchInput = create(proto.DispatchInputSchema, {
    name: "env",
    type: "choice",
    description: "Target environment",
    required: true,
    default: "staging",
    options: ["staging", "production"],
  });
  const sampleFlow = create(proto.FlowSchema, {
    id: "flow-1",
    createdAt: ts1,
    updatedAt: ts2,
    workspaceId: "ws-1",
    concurrency: 2,
    health: proto.FlowHealth.PASSING,
    lastRunAt: ts2,
    lastRunNumber: 42,
    nextScheduledAt: ts2,
    scheduled: true,
    source: "enactr",
    owner: "acme",
    repo: "payments",
    path: ".enactr/flows",
    file: "release.yaml",
    displayName: "Release",
    onDefaultBranch: true,
    state: "active",
    flowRef: "enactr://ops/release",
  });
  const sampleAction = create(proto.ActionSchema, {
    id: "act-1",
    runId: "run-1",
    key: "deploy",
    label: "Deploy",
    actionType: "command",
    state: "running",
    command: "echo deploy",
    image: "alpine:3.21",
    agentQuery: { pool: "ci" },
    env: { APP_ENV: "prod" },
    dependsOn: ["build"],
    parentGroupId: "grp-1",
    sortOrder: 3,
    exitCode: 0,
    agentId: "agent-1",
    retryCount: 1,
    maxRetries: 3,
    parallelism: 2,
    parallelIndex: 1,
    priority: 10,
    createdAt: ts1,
    startedAt: ts1,
    finishedAt: ts2,
    isTerminal: false,
    generatedByActionId: "gen-1",
    timeout: create(DurationSchema, { seconds: 900n, nanos: 0 }),
    environmentVariables: { REGION: "us-east-1" },
    prompt: "Proceed?",
    inputFields: [sampleDispatchInput],
    matrixValues: { arch: "amd64" },
    errorType: "",
    errorReason: "",
    resources: sampleResources,
  });
  const sampleRun = create(proto.RunSchema, {
    id: "run-1",
    flowId: "flow-1",
    number: 42,
    attempt: 2,
    state: "running",
    isTerminal: false,
    eventName: "workflow_dispatch",
    eventAction: "manual",
    ref: "refs/heads/main",
    refName: "main",
    refType: "branch",
    sha: "deadbeef",
    message: "Ship v1.2.3",
    definitionSha: "def123",
    definitionBlobSha: "blob123",
    headRef: "feat/x",
    baseRef: "main",
    headSha: "head123",
    pullRequestNumber: 99,
    headRepository: "acme/payments",
    actor: "alice",
    triggeringActor: "bob",
    trusted: true,
    inputs: { env: "production" },
    triggerId: "trig-1",
    triggeredAt: ts1,
    env: { FOO: "bar" },
    metaData: { ticket: "CHG-1" },
    createdAt: ts1,
    startedAt: ts1,
    finishedAt: ts2,
    actorUserId: "u-1",
    triggeringActorUserId: "u-2",
  });
  const sampleAnnotation = create(proto.AnnotationSchema, {
    id: "ann-1",
    runId: "run-1",
    actionId: "act-1",
    style: "info",
    body: "Rollout healthy",
    createdAt: ts1,
  });
  const sampleMetadata = create(proto.MetadataSchema, {
    flowId: "flow-1",
    scope: "branch:main",
    key: "release.digest",
    value: "sha256:abc",
    runId: "run-1",
    actionId: "act-1",
    createdAt: ts1,
    updatedAt: ts2,
  });
  const sampleSecret = create(proto.WorkspaceSecretSchema, {
    id: "sec-1",
    name: "DEPLOY_TOKEN",
    workspaceId: "ws-1",
    createdBy: "u-1",
    createdAt: ts1,
    updatedAt: ts2,
  });
  const sampleSecretEvent = create(proto.WorkspaceSecretEventSchema, {
    id: 9007199254740993n,
    eventType: "put",
    secretNames: ["DEPLOY_TOKEN"],
    actorId: "u-1",
    actionId: "act-1",
    runId: "run-1",
    createdAt: ts1,
    actorDisplay: "alice@acme.io",
    flowName: "Release",
    runNumber: 42,
    actionLabel: "Deploy",
  });
  const sampleVariable = create(proto.WorkspaceVariableSchema, {
    id: "var-1",
    name: "REGION",
    value: "us-east-1",
    workspaceId: "ws-1",
    createdBy: "u-1",
    createdAt: ts1,
    updatedAt: ts2,
  });

  it("round-trips all 7 FlowService RPC request & response schemas + mapper", () => {
    // 1. GetFlow
    expect(roundTrip(proto.GetFlowRequestSchema, { flowRef: "enactr://ops/release" }).flowRef).toBe("enactr://ops/release");
    const getRes = roundTrip(proto.GetFlowResponseSchema, { flow: sampleFlow });
    expect(mapFlow(getRes.flow!).health).toBe(proto.FlowHealth.PASSING);
    expect(mapFlow(getRes.flow!).createdAt?.toISOString()).toBe("2026-05-01T12:00:00.000Z");

    // 2. ListFlows
    const listReq = roundTrip(proto.ListFlowsRequestSchema, {
      pageSize: 25,
      pageToken: "tok-1",
      query: "release",
      health: [proto.FlowHealth.PASSING, proto.FlowHealth.FAILING],
      idleDays: 7,
      sort: proto.FlowSort.LAST_RUN,
      repositoryRef: "github://acme/payments",
    });
    expect(listReq.health).toEqual([proto.FlowHealth.PASSING, proto.FlowHealth.FAILING]);
    expect(listReq.sort).toBe(proto.FlowSort.LAST_RUN);
    const listRes = roundTrip(proto.ListFlowsResponseSchema, {
      flows: [sampleFlow],
      nextPageToken: "tok-2",
      totalCount: 1,
    });
    expect(listRes.flows).toHaveLength(1);
    expect(listRes.totalCount).toBe(1);

    // 3. PutFlow
    expect(roundTrip(proto.PutFlowRequestSchema, { flowRef: "enactr://ops/release", content: "actions: []" }).content).toBe("actions: []");
    const putRes = roundTrip(proto.PutFlowResponseSchema, { flow: sampleFlow, sha: "abc123" });
    expect(putRes.sha).toBe("abc123");

    // 4. GetFlowSource
    expect(roundTrip(proto.GetFlowSourceRequestSchema, { flowRef: "enactr://ops/release" }).flowRef).toBe("enactr://ops/release");
    expect(roundTrip(proto.GetFlowSourceResponseSchema, { content: "name: x", sha: "s1" })).toMatchObject({ content: "name: x", sha: "s1" });

    // 5. DeleteFlow
    expect(roundTrip(proto.DeleteFlowRequestSchema, { flowRef: "enactr://ops/release" }).flowRef).toBe("enactr://ops/release");
    expect(roundTrip(proto.DeleteFlowResponseSchema, {})).toBeDefined();

    // 6. DisableFlow
    expect(roundTrip(proto.DisableFlowRequestSchema, { flowRef: "enactr://ops/release", reason: "maintenance" }).reason).toBe("maintenance");
    expect(roundTrip(proto.DisableFlowResponseSchema, { flow: sampleFlow }).flow?.id).toBe("flow-1");

    // 7. EnableFlow
    expect(roundTrip(proto.EnableFlowRequestSchema, { flowRef: "enactr://ops/release" }).flowRef).toBe("enactr://ops/release");
    expect(roundTrip(proto.EnableFlowResponseSchema, { flow: sampleFlow }).flow?.id).toBe("flow-1");
  });

  it("round-trips all 11 RunService RPC request & response schemas + enums/Resources/DispatchInput + mappers", () => {
    // 8. CreateRun
    const createReq = roundTrip(proto.CreateRunRequestSchema, {
      flowRef: "enactr://ops/release",
      ref: "main",
      env: { A: "1" },
      metaData: { K: "V" },
      inputs: { env: "production" },
    });
    expect(createReq.inputs).toEqual({ env: "production" });
    const createRes = roundTrip(proto.CreateRunResponseSchema, { run: sampleRun });
    expect(mapRun(createRes.run!).inputs).toEqual({ env: "production" });

    // 9. GetDispatchInputs
    expect(roundTrip(proto.GetDispatchInputsRequestSchema, { flowRef: "enactr://ops/release", ref: "main" }).ref).toBe("main");
    const dispRes = roundTrip(proto.GetDispatchInputsResponseSchema, {
      ref: "refs/heads/main",
      refType: "branch",
      sha: "deadbeef",
      inputs: [sampleDispatchInput],
    });
    expect(mapDispatchInputs(dispRes).inputs[0]?.options).toEqual(["staging", "production"]);

    // 10. GetRun
    expect(roundTrip(proto.GetRunRequestSchema, { flowRef: "enactr://ops/release", runNumber: 42 }).runNumber).toBe(42);
    const getRunRes = roundTrip(proto.GetRunResponseSchema, {
      run: sampleRun,
      graph: {
        entries: [
          {
            kind: proto.ActionGraphEntryKind.ACTION,
            level: 0,
            action: sampleAction,
            fanoutKind: proto.ActionGraphFanoutKind.MATRIX,
            aggregateState: "running",
            aggregateStartedAt: ts1,
            aggregateFinishedAt: ts2,
            count: 2,
            label: "Deploy Matrix",
          },
        ],
      },
      commitUrl: "https://github.com/acme/payments/commit/deadbeef",
      headCommitUrl: "https://github.com/acme/payments/commit/head123",
      pullRequestUrl: "https://github.com/acme/payments/pull/99",
      supersededActionIds: { "old-1": "act-1" },
      annotations: [sampleAnnotation],
    });
    const snap = mapRunSnapshot(getRunRes);
    expect(snap.graph.entries[0]?.kind).toBe(proto.ActionGraphEntryKind.ACTION);
    expect(snap.graph.entries[0]?.fanoutKind).toBe(proto.ActionGraphFanoutKind.MATRIX);
    expect(snap.graph.entries[0]?.action?.resources).toEqual({ cpu: "2", memory: "4Gi" });
    expect(snap.graph.entries[0]?.action?.timeoutMs).toBe(900_000);
    expect(snap.supersededActionIds).toEqual({ "old-1": "act-1" });

    // 11. ListRuns
    expect(roundTrip(proto.ListRunsRequestSchema, { flowRef: "enactr://ops/release", state: "running", pageSize: 10, pageToken: "p1" }).pageSize).toBe(10);
    expect(roundTrip(proto.ListRunsResponseSchema, { runs: [sampleRun], nextPageToken: "p2" }).runs).toHaveLength(1);

    // 12. CancelRun
    expect(roundTrip(proto.CancelRunRequestSchema, { flowRef: "enactr://ops/release", runNumber: 42 }).runNumber).toBe(42);
    expect(roundTrip(proto.CancelRunResponseSchema, { run: sampleRun }).run?.id).toBe("run-1");

    // 13. RetryRun
    expect(roundTrip(proto.RetryRunRequestSchema, { flowRef: "enactr://ops/release", runNumber: 42, failedOnly: true }).failedOnly).toBe(true);
    expect(roundTrip(proto.RetryRunResponseSchema, { run: sampleRun }).run?.attempt).toBe(2);

    // 14. ApproveRun
    expect(roundTrip(proto.ApproveRunRequestSchema, { runRef: "enactr://ops/release#42" }).runRef).toBe("enactr://ops/release#42");
    expect(roundTrip(proto.ApproveRunResponseSchema, { run: sampleRun }).run?.trusted).toBe(true);

    // 15. UnblockAction
    expect(roundTrip(proto.UnblockActionRequestSchema, { actionId: "act-1", fields: { ticket: "CHG-1" } }).fields).toEqual({ ticket: "CHG-1" });
    const unblockRes = roundTrip(proto.UnblockActionResponseSchema, { action: sampleAction });
    expect(mapRunAction(unblockRes.action!).inputFields).toHaveLength(1);

    // 16. SetMetaData
    expect(roundTrip(proto.SetMetaDataRequestSchema, { runId: "run-1", key: "k", value: "v" }).value).toBe("v");
    expect(roundTrip(proto.SetMetaDataResponseSchema, {})).toBeDefined();

    // 17. GetMetaData
    expect(roundTrip(proto.GetMetaDataRequestSchema, { runId: "run-1", key: "k" }).key).toBe("k");
    expect(roundTrip(proto.GetMetaDataResponseSchema, { value: "v" }).value).toBe("v");

    // 18. CreateAnnotation
    expect(roundTrip(proto.CreateAnnotationRequestSchema, { runId: "run-1", actionId: "act-1", style: "warning", body: "heads up" }).style).toBe("warning");
    const annRes = roundTrip(proto.CreateAnnotationResponseSchema, { annotation: sampleAnnotation });
    expect(mapAnnotation(annRes.annotation!).body).toBe("Rollout healthy");
  });

  it("round-trips all 3 MetadataService RPCs including tri-state proto3 optional scope presence", () => {
    // 19. GetMetadata: undefined vs "" vs "branch:main"
    const absent = roundTrip(proto.GetMetadataRequestSchema, { flowRef: "enactr://ops/release", key: "k" });
    const empty = roundTrip(proto.GetMetadataRequestSchema, { flowRef: "enactr://ops/release", key: "k", scope: "" });
    const scoped = roundTrip(proto.GetMetadataRequestSchema, { flowRef: "enactr://ops/release", key: "k", scope: "branch:main" });
    expect(absent.scope).toBeUndefined();
    expect(empty.scope).toBe("");
    expect(scoped.scope).toBe("branch:main");
    const getRes = roundTrip(proto.GetMetadataResponseSchema, { metadata: sampleMetadata });
    expect(mapMetadata(getRes.metadata!).scope).toBe("branch:main");

    // 20. ListMetadata
    expect(roundTrip(proto.ListMetadataRequestSchema, { flowRef: "enactr://ops/release" }).scope).toBeUndefined();
    expect(roundTrip(proto.ListMetadataRequestSchema, { flowRef: "enactr://ops/release", scope: "" }).scope).toBe("");
    expect(roundTrip(proto.ListMetadataRequestSchema, { flowRef: "enactr://ops/release", scope: "branch:main" }).scope).toBe("branch:main");
    expect(roundTrip(proto.ListMetadataResponseSchema, { metadata: [sampleMetadata] }).metadata).toHaveLength(1);

    // 21. DeleteMetadata
    expect(roundTrip(proto.DeleteMetadataRequestSchema, { flowRef: "enactr://ops/release", key: "k" }).scope).toBeUndefined();
    expect(roundTrip(proto.DeleteMetadataRequestSchema, { flowRef: "enactr://ops/release", key: "k", scope: "" }).scope).toBe("");
    expect(roundTrip(proto.DeleteMetadataRequestSchema, { flowRef: "enactr://ops/release", key: "k", scope: "branch:main" }).scope).toBe("branch:main");
    expect(roundTrip(proto.DeleteMetadataResponseSchema, {})).toBeDefined();
  });

  it("round-trips all 4 SecretService RPCs (including 64-bit WorkspaceSecretEvent.id) + mappers", () => {
    // 22. PutSecret
    const putReq = roundTrip(proto.PutSecretRequestSchema, {
      name: "DEPLOY_TOKEN",
      value: new TextEncoder().encode("top-secret"),
    });
    expect(new TextDecoder().decode(putReq.value)).toBe("top-secret");
    const putRes = roundTrip(proto.PutSecretResponseSchema, { secret: sampleSecret });
    expect(mapSecret(putRes.secret!).name).toBe("DEPLOY_TOKEN");

    // 23. ListSecrets
    expect(roundTrip(proto.ListSecretsRequestSchema, {})).toBeDefined();
    expect(roundTrip(proto.ListSecretsResponseSchema, { secrets: [sampleSecret] }).secrets).toHaveLength(1);

    // 24. DeleteSecret
    expect(roundTrip(proto.DeleteSecretRequestSchema, { name: "DEPLOY_TOKEN" }).name).toBe("DEPLOY_TOKEN");
    expect(roundTrip(proto.DeleteSecretResponseSchema, {})).toBeDefined();

    // 25. ListSecretEvents
    const evReq = roundTrip(proto.ListSecretEventsRequestSchema, { name: "DEPLOY_TOKEN", limit: 50, beforeId: 9007199254740993n });
    expect(evReq.beforeId).toBe(9007199254740993n);
    const evRes = roundTrip(proto.ListSecretEventsResponseSchema, { events: [sampleSecretEvent] });
    const mappedEv = mapSecretEvent(evRes.events[0]!);
    expect(mappedEv.id).toBe(9007199254740993n);
    expect(mappedEv.secretNames).toEqual(["DEPLOY_TOKEN"]);
  });

  it("round-trips all 4 VariableService RPCs + mapper", () => {
    // 26. PutVariable
    expect(roundTrip(proto.PutVariableRequestSchema, { name: "REGION", value: "us-east-1" }).value).toBe("us-east-1");
    const putRes = roundTrip(proto.PutVariableResponseSchema, { variable: sampleVariable });
    expect(mapVariable(putRes.variable!).value).toBe("us-east-1");

    // 27. GetVariable
    expect(roundTrip(proto.GetVariableRequestSchema, { name: "REGION" }).name).toBe("REGION");
    expect(roundTrip(proto.GetVariableResponseSchema, { variable: sampleVariable }).variable?.id).toBe("var-1");

    // 28. ListVariables
    expect(roundTrip(proto.ListVariablesRequestSchema, {})).toBeDefined();
    expect(roundTrip(proto.ListVariablesResponseSchema, { variables: [sampleVariable] }).variables).toHaveLength(1);

    // 29. DeleteVariable
    expect(roundTrip(proto.DeleteVariableRequestSchema, { name: "REGION" }).name).toBe("REGION");
    expect(roundTrip(proto.DeleteVariableResponseSchema, {})).toBeDefined();
  });

  it("round-trips both ActionContextService RPCs (UploadActions & SetMetadata) and verifies total 31 RPCs", () => {
    // 30. UploadActions
    const upReq = roundTrip(proto.UploadActionsRequestSchema, {
      runId: "run-1",
      actionId: "act-1",
      actionsYaml: "actions:\n  - key: s1\n    command: echo ok\n",
    });
    expect(upReq.actionsYaml).toContain("echo ok");
    const upRes = roundTrip(proto.UploadActionsResponseSchema, {
      actionsCreated: 1,
      insertedActions: [sampleAction],
    });
    expect(upRes.actionsCreated).toBe(1);
    expect(upRes.insertedActions[0]?.resources).toMatchObject({ cpu: "2", memory: "4Gi" });

    // 31. SetMetadata
    expect(roundTrip(proto.SetMetadataRequestSchema, { key: "release.digest", value: "sha256:abc" }).key).toBe("release.digest");
    expect(roundTrip(proto.SetMetadataResponseSchema, { metadata: sampleMetadata }).metadata?.value).toBe("sha256:abc");

    const totalMethods =
      Object.keys(proto.FlowService.method).length +
      Object.keys(proto.RunService.method).length +
      Object.keys(proto.MetadataService.method).length +
      Object.keys(proto.SecretService.method).length +
      Object.keys(proto.VariableService.method).length +
      Object.keys(proto.ActionContextService.method).length;
    expect(totalMethods).toBe(31);
  });
});
