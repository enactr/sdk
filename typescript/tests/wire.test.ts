import {
  create,
  fromBinary,
  toBinary,
  type DescMessage,
  type MessageInitShape,
  type MessageShape,
} from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { createServer, type IncomingHttpHeaders, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import { afterEach, describe, expect, it } from "vitest";
import { ActionContext } from "../src/action.js";
import { commandAction, Flow } from "../src/flow/index.js";
import {
  createEnactrClient,
  EnactrError,
  isEnactrError,
  type EnactrErrorCode,
} from "../src/index.js";
import { redactSensitiveText, sanitizeErrorDetails } from "../src/errors.js";
import * as proto from "../src/proto.js";

const RAW_API_TOKEN = "en_api_loopback_wire_secret_token_999-";
const ACTION_JWT = "eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiJhY3Qtd2lyZS0xIn0.c2lnX3dpcmVfYWN0aW9u-";
const TS_1 = timestampFromDate(new Date("2026-06-01T10:00:00.000Z"));
const TS_2 = timestampFromDate(new Date("2026-06-01T10:05:00.000Z"));

interface RecordedRequest {
  readonly method: string;
  readonly path: string;
  readonly headers: IncomingHttpHeaders;
  readonly body: Buffer;
}

type RouteHandler = (
  req: RecordedRequest,
  res: ServerResponse,
) => void | Promise<void>;

interface LoopbackServer {
  readonly url: string;
  readonly requests: RecordedRequest[];
  readonly authRequests: RecordedRequest[];
  readonly rpcRequests: RecordedRequest[];
  setAuthHandler: (handler: RouteHandler) => void;
  onRpc: (procedure: string, handler: RouteHandler) => void;
  close: () => Promise<void>;
}

function readRequestBody(req: IncomingMessage): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    req.on("data", (chunk: Buffer | string) => {
      chunks.push(typeof chunk === "string" ? Buffer.from(chunk) : chunk);
    });
    req.on("end", () => resolve(Buffer.concat(chunks)));
    req.on("error", reject);
  });
}

function sendJson(
  res: ServerResponse,
  status: number,
  payload: unknown,
  headers?: Record<string, string>,
): void {
  const body = JSON.stringify(payload);
  res.writeHead(status, {
    "content-type": "application/json",
    "content-length": String(Buffer.byteLength(body)),
    ...headers,
  });
  res.end(body);
}

function sendProto<T extends DescMessage>(
  res: ServerResponse,
  schema: T,
  init: MessageInitShape<T>,
  headers?: Record<string, string>,
): void {
  const bytes = toBinary(schema, create(schema, init));
  res.writeHead(200, {
    "content-type": "application/proto",
    "content-length": String(bytes.byteLength),
    ...headers,
  });
  res.end(Buffer.from(bytes));
}

function sendConnectError(
  res: ServerResponse,
  httpStatus: number,
  connectCode: string,
  message: string,
  headers?: Record<string, string>,
): void {
  sendJson(res, httpStatus, { code: connectCode, message }, headers);
}

function sendRawHttpError(
  res: ServerResponse,
  httpStatus: number,
  body = "error",
  headers?: Record<string, string>,
): void {
  res.writeHead(httpStatus, {
    "content-type": "text/plain",
    "content-length": String(Buffer.byteLength(body)),
    ...headers,
  });
  res.end(body);
}

function decodeProto<T extends DescMessage>(schema: T, body: Buffer): MessageShape<T> {
  return fromBinary(schema, new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
}

const activeServers: LoopbackServer[] = [];

async function startLoopbackServer(opts?: {
  initialJwtPrefix?: string;
  expiresIn?: number;
}): Promise<LoopbackServer> {
  const requests: RecordedRequest[] = [];
  const authRequests: RecordedRequest[] = [];
  const rpcRequests: RecordedRequest[] = [];
  const rpcHandlers = new Map<string, RouteHandler>();
  let tokenSeq = 0;

  let authHandler: RouteHandler = (_req, res) => {
    tokenSeq += 1;
    const prefix = opts?.initialJwtPrefix ?? "eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiJ3aXJlIn0";
    sendJson(res, 200, {
      access_token: `${prefix}.sig_${tokenSeq}`,
      expires_in: opts?.expiresIn ?? 900,
    });
  };

  const server: Server = createServer(async (req, res) => {
    try {
      const body = await readRequestBody(req);
      const path = new URL(req.url ?? "/", "http://127.0.0.1").pathname;
      const recorded: RecordedRequest = {
        method: req.method ?? "GET",
        path,
        headers: req.headers,
        body,
      };
      requests.push(recorded);

      if (path === "/auth/token" && recorded.method === "POST") {
        authRequests.push(recorded);
        await authHandler(recorded, res);
        return;
      }

      rpcRequests.push(recorded);
      const handler = rpcHandlers.get(path);
      if (!handler) {
        sendConnectError(res, 404, "unimplemented", `No wire handler registered for ${path}`);
        return;
      }
      await handler(recorded, res);
    } catch (err) {
      if (!res.headersSent) {
        sendConnectError(res, 500, "internal", err instanceof Error ? err.message : String(err));
      } else {
        res.destroy();
      }
    }
  });

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => resolve());
  });

  const addr = server.address();
  if (!addr || typeof addr === "string") {
    throw new Error("Unexpected loopback address");
  }

  const handle: LoopbackServer = {
    url: `http://127.0.0.1:${addr.port}`,
    requests,
    authRequests,
    rpcRequests,
    setAuthHandler: (handler) => {
      authHandler = handler;
    },
    onRpc: (procedure, handler) => {
      rpcHandlers.set(procedure, handler);
    },
    close: async () => {
      server.closeAllConnections?.();
      await new Promise<void>((resolve) => server.close(() => resolve()));
    },
  };

  activeServers.push(handle);
  return handle;
}

afterEach(async () => {
  while (activeServers.length > 0) {
    const srv = activeServers.pop()!;
    await srv.close();
  }
});

function sampleFlowInit(flowRef = "enactr://ops/release", id = "flow-1"): MessageInitShape<typeof proto.FlowSchema> {
  return {
    id,
    createdAt: TS_1,
    updatedAt: TS_2,
    workspaceId: "ws-1",
    concurrency: 2,
    health: proto.FlowHealth.PASSING,
    lastRunAt: TS_2,
    lastRunNumber: 7,
    nextScheduledAt: TS_2,
    scheduled: true,
    source: "enactr",
    owner: "acme",
    repo: "payments",
    path: ".enactr/flows",
    file: "release.yaml",
    displayName: "Release",
    onDefaultBranch: true,
    state: "active",
    flowRef,
  };
}

function sampleRunInit(overrides?: MessageInitShape<typeof proto.RunSchema>): MessageShape<typeof proto.RunSchema> {
  return create(proto.RunSchema, {
    id: "run-1",
    flowId: "flow-1",
    number: 7,
    attempt: 1,
    state: "running",
    isTerminal: false,
    eventName: "workflow_dispatch",
    eventAction: "manual",
    ref: "refs/heads/main",
    refName: "main",
    refType: "branch",
    sha: "deadbeef",
    message: "Deploy",
    trusted: true,
    inputs: { env: "staging" },
    env: { FOO: "bar" },
    metaData: { ticket: "CHG-1" },
    createdAt: TS_1,
    startedAt: TS_1,
    ...overrides,
  });
}

function sampleActionInit(overrides?: MessageInitShape<typeof proto.ActionSchema>): MessageShape<typeof proto.ActionSchema> {
  return create(proto.ActionSchema, {
    id: "act-uuid-1",
    runId: "run-1",
    key: "approve-prod",
    label: "Approve production",
    actionType: "block",
    state: "blocked",
    isTerminal: false,
    prompt: "Confirm rollout?",
    createdAt: TS_1,
    ...overrides,
  });
}

describe("Wire contract 1: Auth, singleflight, proactive/reactive refresh, timeouts & abort hygiene", () => {
  it("coalesces 25 concurrent cold-cache calls into exactly 1 POST /auth/token", async () => {
    const srv = await startLoopbackServer();
    let tokenCalls = 0;
    srv.setAuthHandler(async (req, res) => {
      tokenCalls += 1;
      const body = JSON.parse(req.body.toString("utf8")) as { token: string };
      expect(body.token).toBe(RAW_API_TOKEN);
      expect(req.headers["user-agent"]).toBe("enactr-sdk-typescript/0.1.0");
      await new Promise((r) => setTimeout(r, 25));
      sendJson(res, 200, {
        access_token: "eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiJjb2xkIn0.sig_single",
        expires_in: 900,
      });
    });

    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      const parsed = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(parsed.flowRef) });
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });

    const results = await Promise.all(
      Array.from({ length: 25 }, (_, i) => client.flows.get(`enactr://ops/flow-${i}`)),
    );

    expect(results).toHaveLength(25);
    expect(tokenCalls).toBe(1);
    expect(srv.authRequests).toHaveLength(1);
    expect(srv.rpcRequests).toHaveLength(25);
    for (const r of srv.rpcRequests) {
      expect(r.headers["authorization"]).toBe("Bearer eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiJjb2xkIn0.sig_single");
    }
  });

  it("proactive refresh coalesces into 1 exchange; reactive unauthenticated refreshes once and replays", async () => {
    const srv = await startLoopbackServer();
    let nowMs = 2_000_000;
    let tokenSeq = 0;

    srv.setAuthHandler(async (_req, res) => {
      tokenSeq += 1;
      await new Promise((r) => setTimeout(r, 15));
      sendJson(res, 200, {
        access_token: `eyJhbGciOiJFUzI1NiJ9.eyJ2Ij${tokenSeq}9.sig_${tokenSeq}`,
        expires_in: 900,
      });
    });

    let revokeOnce = false;
    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      if (revokeOnce) {
        revokeOnce = false;
        sendConnectError(res, 401, "unauthenticated", "token expired");
        return;
      }
      const parsed = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(parsed.flowRef) });
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      clock: { now: () => nowMs },
      env: {},
    });

    // 1. Cold exchange -> gen 1
    await client.flows.get("enactr://ops/1");
    expect(srv.authRequests).toHaveLength(1);

    // 2. Advance to T - 120s (780s elapsed) -> 10 concurrent calls trigger exactly 1 proactive refresh -> gen 2
    nowMs += 780_000;
    await Promise.all(Array.from({ length: 10 }, () => client.flows.get("enactr://ops/2")));
    expect(srv.authRequests).toHaveLength(2);

    // 3. Reactive unauthenticated -> 1 refresh -> gen 3 + 1 replay succeeds
    revokeOnce = true;
    const rpcCountBefore = srv.rpcRequests.length;
    const flow = await client.flows.get("enactr://ops/3");
    expect(flow.flowRef).toBe("enactr://ops/3");
    expect(srv.authRequests).toHaveLength(3);
    expect(srv.rpcRequests.length - rpcCountBefore).toBe(2);
    expect(srv.rpcRequests[srv.rpcRequests.length - 1]!.headers["authorization"]).toBe(
      "Bearer eyJhbGciOiJFUzI1NiJ9.eyJ2Ij39.sig_3",
    );
  });

  it("fails immediately without retrying on 401 or 403 from /auth/token", async () => {
    for (const [status, expectedCode] of [
      [401, "unauthenticated"],
      [403, "permission_denied"],
    ] as const) {
      const srv = await startLoopbackServer();
      srv.setAuthHandler((_req, res) => {
        sendJson(res, status, { error: "denied" });
      });
      srv.onRpc("/enactr.v1.FlowService/GetFlow", (_req, res) => {
        sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit() });
      });

      const client = createEnactrClient({
        serverUrl: srv.url,
        apiToken: RAW_API_TOKEN,
        env: {},
      });

      await expect(client.flows.get("enactr://ops/a")).rejects.toSatisfy(
        (err: unknown) => isEnactrError(err, expectedCode),
      );
      expect(srv.authRequests).toHaveLength(1);
      expect(srv.rpcRequests).toHaveLength(0);
    }
  });

  it("maps exhausted HTTP 429 on /auth/token to resource_exhausted and honors Retry-After > 2s bounded by timeoutMs", async () => {
    const srv = await startLoopbackServer();
    const recordedSleeps: number[] = [];
    let nowMs = 5_000_000;

    srv.setAuthHandler((_req, res) => {
      sendJson(res, 429, { error: "rate limited" }, { "retry-after": "5" });
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      timeoutMs: 20_000,
      clock: {
        now: () => nowMs,
        sleep: async (ms) => {
          recordedSleeps.push(ms);
          nowMs += ms;
        },
        random: () => 0.5,
      },
      env: {},
    });

    await expect(client.flows.get("enactr://ops/a")).rejects.toSatisfy(
      (err: unknown) => isEnactrError(err, "resource_exhausted"),
    );
    expect(srv.authRequests).toHaveLength(3);
    // Retry-After: 5 -> 5000ms NOT clamped to 2000ms!
    expect(recordedSleeps).toEqual([5_000, 5_000]);
  });

  it("times out a stalled /auth/token without deadlocking #inFlight and recovers on subsequent call", async () => {
    const srv = await startLoopbackServer();
    let stallFirst = true;

    srv.setAuthHandler((_req, res) => {
      if (stallFirst) {
        stallFirst = false;
        // Intentionally never respond until connection closes
        return;
      }
      sendJson(res, 200, {
        access_token: "eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiJyZWNvdmVyIn0.sig_ok",
        expires_in: 900,
      });
    });

    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      const parsed = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(parsed.flowRef) });
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      timeoutMs: 120,
      env: {},
    });

    // Pass a longer per-RPC timeout so TokenManager's own 120ms /auth/token timeout is what triggers
    const start = Date.now();
    await expect(client.flows.get("enactr://ops/stalled", { timeoutMs: 2_000 })).rejects.toSatisfy(
      (err: unknown) => isEnactrError(err, "unavailable") && err.message.includes("timed out"),
    );
    expect(Date.now() - start).toBeLessThan(1_000);

    // Subsequent call must succeed cleanly (proving #inFlight was cleared)
    const flow = await client.flows.get("enactr://ops/recovered");
    expect(flow.flowRef).toBe("enactr://ops/recovered");
    expect(srv.authRequests).toHaveLength(2);
  });

  it("handles already-aborted and mid-flight aborted AbortSignal on cold cache with zero UnhandledPromiseRejection", async () => {
    const unhandled: unknown[] = [];
    const onUnhandled = (reason: unknown) => {
      unhandled.push(reason);
    };
    process.on("unhandledRejection", onUnhandled);

    try {
      const srv = await startLoopbackServer();
      srv.setAuthHandler(async (_req, res) => {
        await new Promise((r) => setTimeout(r, 40));
        sendJson(res, 401, { error: "unauthorized" });
      });

      const client = createEnactrClient({
        serverUrl: srv.url,
        apiToken: RAW_API_TOKEN,
        env: {},
      });

      // 1. Already-aborted signal on cold cache -> rejects immediately, 0 /auth/token calls
      const preAborted = new AbortController();
      preAborted.abort(new DOMException("already canceled", "AbortError"));
      await expect(client.flows.get("enactr://ops/a", { signal: preAborted.signal })).rejects.toMatchObject({
        name: "AbortError",
      });
      expect(srv.authRequests).toHaveLength(0);

      // 2. Mid-flight abort where all callers leave before /auth/token rejects with 401
      const midAbort = new AbortController();
      const pending = client.flows.get("enactr://ops/b", { signal: midAbort.signal });
      setTimeout(() => midAbort.abort(new DOMException("mid abort", "AbortError")), 10);
      await expect(pending).rejects.toMatchObject({ name: "AbortError" });

      // Wait for background /auth/token rejection to settle and verify no unhandledRejection fired
      await new Promise((r) => setTimeout(r, 70));
      expect(unhandled).toHaveLength(0);
    } finally {
      process.off("unhandledRejection", onUnhandled);
    }
  });
});

describe("Wire contract 2: Headers & ActionContext direct-bearer RPCs", () => {
  it("sends required Connect/SDK headers and includes enactr-workspace only when configured", async () => {
    const srv = await startLoopbackServer();
    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      const parsed = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(parsed.flowRef) });
    });

    const baseClient = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });

    await baseClient.flows.get("enactr://ops/no-ws");
    const wsClient = baseClient.withWorkspace("acme-prod");
    await wsClient.flows.get("enactr://ops/with-ws");
    const clearedClient = wsClient.withWorkspace(undefined);
    await clearedClient.flows.get("enactr://ops/cleared-ws");

    // Shared TokenManager across withWorkspace clones -> only 1 /auth/token
    expect(srv.authRequests).toHaveLength(1);
    expect(srv.rpcRequests).toHaveLength(3);

    for (const r of srv.rpcRequests) {
      expect(r.headers["authorization"]).toMatch(/^Bearer eyJ/);
      expect(r.headers["connect-protocol-version"]).toBe("1");
      expect(r.headers["user-agent"]).toBe("enactr-sdk-typescript/0.1.0");
      expect(r.headers["content-type"]).toBe("application/proto");
    }

    expect(srv.rpcRequests[0]!.headers["enactr-workspace"]).toBeUndefined();
    expect(srv.rpcRequests[1]!.headers["enactr-workspace"]).toBe("acme-prod");
    expect(srv.rpcRequests[2]!.headers["enactr-workspace"]).toBeUndefined();
  });

  it("ActionContext invokes all 7 runtime/control-plane RPCs directly with ENACTR_ACTION_TOKEN, 0 /auth/token, and no enactr-workspace", async () => {
    const srv = await startLoopbackServer();

    srv.onRpc("/enactr.runtime.v1.ActionContextService/UploadActions", (req, res) => {
      const parsed = decodeProto(proto.UploadActionsRequestSchema, req.body);
      expect(parsed.runId).toBe("run-pod-1");
      expect(parsed.actionId).toBe("act-pod-1");
      expect(parsed.actionsYaml).toContain("echo dynamic");
      sendProto(res, proto.UploadActionsResponseSchema, {
        actionsCreated: 1,
        insertedActions: [sampleActionInit({ id: "inserted-1", key: "dyn-step", state: "queued" })],
      });
    });

    srv.onRpc("/enactr.runtime.v1.ActionContextService/SetMetadata", (req, res) => {
      const parsed = decodeProto(proto.SetMetadataRequestSchema, req.body);
      expect(parsed.key).toBe("release.digest");
      expect(parsed.value).toBe("sha256:abc");
      sendProto(res, proto.SetMetadataResponseSchema, {
        metadata: {
          flowId: "flow-pod-1",
          scope: "",
          key: parsed.key,
          value: parsed.value,
          runId: "run-pod-1",
          actionId: "act-pod-1",
          createdAt: TS_1,
          updatedAt: TS_2,
        },
      });
    });

    const receivedGetMetaScopes: Array<string | undefined> = [];
    srv.onRpc("/enactr.v1.MetadataService/GetMetadata", (req, res) => {
      const parsed = decodeProto(proto.GetMetadataRequestSchema, req.body);
      receivedGetMetaScopes.push(parsed.scope);
      sendProto(res, proto.GetMetadataResponseSchema, {
        metadata: {
          flowId: "flow-pod-1",
          scope: parsed.scope ?? "",
          key: parsed.key,
          value: "sha256:abc",
        },
      });
    });

    srv.onRpc("/enactr.v1.MetadataService/ListMetadata", (req, res) => {
      const parsed = decodeProto(proto.ListMetadataRequestSchema, req.body);
      expect(parsed.scope).toBe("staging");
      sendProto(res, proto.ListMetadataResponseSchema, {
        metadata: [
          { flowId: "flow-pod-1", scope: "staging", key: "release.digest", value: "sha256:abc" },
        ],
      });
    });

    srv.onRpc("/enactr.v1.RunService/SetMetaData", (req, res) => {
      const parsed = decodeProto(proto.SetMetaDataRequestSchema, req.body);
      expect(parsed).toMatchObject({ runId: "run-pod-1", key: "deploy.url", value: "https://app.example" });
      sendProto(res, proto.SetMetaDataResponseSchema, {});
    });

    srv.onRpc("/enactr.v1.RunService/GetMetaData", (req, res) => {
      const parsed = decodeProto(proto.GetMetaDataRequestSchema, req.body);
      expect(parsed).toMatchObject({ runId: "run-pod-1", key: "deploy.url" });
      sendProto(res, proto.GetMetaDataResponseSchema, { value: "https://app.example" });
    });

    const receivedAnnotationActionIds: string[] = [];
    srv.onRpc("/enactr.v1.RunService/CreateAnnotation", (req, res) => {
      const parsed = decodeProto(proto.CreateAnnotationRequestSchema, req.body);
      receivedAnnotationActionIds.push(parsed.actionId);
      sendProto(res, proto.CreateAnnotationResponseSchema, {
        annotation: {
          id: "ann-pod-1",
          runId: parsed.runId,
          actionId: parsed.actionId,
          style: parsed.style,
          body: parsed.body,
          createdAt: TS_1,
        },
      });
    });

    const ctx = ActionContext.fromEnv({
      env: {
        ENACTR_URL: srv.url,
        ENACTR_ACTION_TOKEN: ACTION_JWT,
        ENACTR_WORKSPACE: "acme-prod",
        ENACTR_RUN_ID: "run-pod-1",
        ENACTR_ACTION_ID: "act-pod-1",
      },
    });

    const uploaded = await ctx.uploadActions([commandAction({ key: "dyn-step", command: "echo dynamic" })]);
    expect(uploaded.actionsCreated).toBe(1);
    expect(uploaded.insertedActions[0]?.id).toBe("inserted-1");

    const setMeta = await ctx.setFlowMetadata("release.digest", "sha256:abc");
    expect(setMeta.value).toBe("sha256:abc");

    const getMeta = await ctx.getFlowMetadata("release.digest");
    expect(getMeta.value).toBe("sha256:abc");
    expect(receivedGetMetaScopes).toEqual([undefined]);

    const listedMeta = await ctx.listFlowMetadata({ scope: "staging" });
    expect(listedMeta).toHaveLength(1);

    await ctx.setRunMetadata("deploy.url", "https://app.example");
    expect(await ctx.getRunMetadata("deploy.url")).toBe("https://app.example");

    const actionAnn = await ctx.annotate({ style: "success", body: "Action passed" });
    const runAnn = await ctx.annotate({ style: "info", body: "Run summary", runLevel: true });
    expect(actionAnn.actionId).toBe("act-pod-1");
    expect(runAnn.actionId).toBe("");
    expect(receivedAnnotationActionIds).toEqual(["act-pod-1", ""]);

    expect(srv.authRequests).toHaveLength(0);
    expect(srv.rpcRequests).toHaveLength(8);
    for (const r of srv.rpcRequests) {
      expect(r.headers["authorization"]).toBe(`Bearer ${ACTION_JWT}`);
      expect(r.headers["connect-protocol-version"]).toBe("1");
      expect(r.headers["user-agent"]).toBe("enactr-sdk-typescript/0.1.0");
      expect(r.headers["enactr-workspace"]).toBeUndefined();
    }
  });
});

describe("Wire contract 3: Idempotent-only retries & Retry-After handling", () => {
  it("retries read-only RPC on HTTP 503 / Connect unavailable and honors Retry-After > 2s without truncating", async () => {
    const srv = await startLoopbackServer();
    let attempts = 0;
    const sleeps: number[] = [];
    let nowMs = 1_000_000;

    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      attempts += 1;
      if (attempts === 1) {
        sendRawHttpError(res, 503, "upstream unavailable", { "retry-after": "4" });
        return;
      }
      if (attempts === 2) {
        sendConnectError(res, 503, "unavailable", "still recovering", { "retry-after": "3" });
        return;
      }
      const parsed = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(parsed.flowRef) });
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      timeoutMs: 30_000,
      clock: {
        now: () => nowMs,
        sleep: async (ms) => {
          sleeps.push(ms);
          nowMs += ms;
        },
        random: () => 0.5,
      },
      env: {},
    });

    const flow = await client.flows.get("enactr://ops/retry-read");
    expect(flow.flowRef).toBe("enactr://ops/retry-read");
    expect(attempts).toBe(3);
    // Retry-After values 4s and 3s are honored directly (NOT clamped to 2000ms)
    expect(sleeps).toEqual([4_000, 3_000]);
  });

  it("retries Connect ResourceExhausted on read-only RPC ONLY when Retry-After header is present", async () => {
    const srv = await startLoopbackServer();
    const sleeps: number[] = [];
    let nowMs = 1_000_000;

    // 1. With Retry-After -> retries and succeeds
    let withHeaderAttempts = 0;
    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      withHeaderAttempts += 1;
      if (withHeaderAttempts === 1) {
        sendConnectError(res, 429, "resource_exhausted", "slow down", { "retry-after": "3" });
        return;
      }
      const parsed = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(parsed.flowRef) });
    });

    // 2. Without Retry-After -> fails immediately on attempt 1 (0 retries)
    let withoutHeaderAttempts = 0;
    srv.onRpc("/enactr.v1.VariableService/GetVariable", (_req, res) => {
      withoutHeaderAttempts += 1;
      sendConnectError(res, 429, "resource_exhausted", "quota exceeded");
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      timeoutMs: 15_000,
      clock: {
        now: () => nowMs,
        sleep: async (ms) => {
          sleeps.push(ms);
          nowMs += ms;
        },
        random: () => 0.5,
      },
      env: {},
    });

    const flow = await client.flows.get("enactr://ops/rl-ok");
    expect(flow.flowRef).toBe("enactr://ops/rl-ok");
    expect(withHeaderAttempts).toBe(2);
    expect(sleeps).toEqual([3_000]);

    await expect(client.variables.get("REGION")).rejects.toSatisfy(
      (err: unknown) => isEnactrError(err, "resource_exhausted"),
    );
    expect(withoutHeaderAttempts).toBe(1);
  });

  it("bounds Retry-After sleep by remaining request timeoutMs", async () => {
    const srv = await startLoopbackServer();
    const sleeps: number[] = [];
    let nowMs = 1_000_000;
    let attempts = 0;

    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      attempts += 1;
      if (attempts === 1) {
        sendConnectError(res, 503, "unavailable", "busy", { "retry-after": "120" });
        return;
      }
      const parsed = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(parsed.flowRef) });
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      timeoutMs: 5_000,
      clock: {
        now: () => nowMs,
        sleep: async (ms) => {
          sleeps.push(ms);
          nowMs += ms;
        },
      },
      env: {},
    });

    await client.flows.get("enactr://ops/bounded-ra", { timeoutMs: 3_500 });
    expect(attempts).toBe(2);
    expect(sleeps).toEqual([3_500]);
  });

  it("never retries mutations (runs.create, secrets.put, runs.unblock, actionContext.uploadActions) on HTTP 503", async () => {
    const srv = await startLoopbackServer();
    const counts: Record<string, number> = {};

    for (const proc of [
      "/enactr.v1.RunService/CreateRun",
      "/enactr.v1.SecretService/PutSecret",
      "/enactr.v1.RunService/UnblockAction",
      "/enactr.runtime.v1.ActionContextService/UploadActions",
    ]) {
      counts[proc] = 0;
      srv.onRpc(proc, (_req, res) => {
        counts[proc] = (counts[proc] ?? 0) + 1;
        sendRawHttpError(res, 503, "unavailable");
      });
    }

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });
    const ctx = ActionContext.fromEnv({
      env: {
        ENACTR_URL: srv.url,
        ENACTR_ACTION_TOKEN: ACTION_JWT,
        ENACTR_RUN_ID: "run-1",
        ENACTR_ACTION_ID: "act-1",
      },
    });

    await expect(client.runs.create({ flowRef: "enactr://ops/app" })).rejects.toSatisfy(
      (err: unknown) => isEnactrError(err, "unavailable"),
    );
    await expect(client.secrets.put("API_KEY", "secret-val")).rejects.toSatisfy(
      (err: unknown) => isEnactrError(err, "unavailable"),
    );
    await expect(client.runs.unblock("act-1")).rejects.toSatisfy(
      (err: unknown) => isEnactrError(err, "unavailable"),
    );
    await expect(ctx.uploadActions([commandAction({ command: "echo hi" })])).rejects.toSatisfy(
      (err: unknown) => isEnactrError(err, "unavailable"),
    );

    expect(counts).toEqual({
      "/enactr.v1.RunService/CreateRun": 1,
      "/enactr.v1.SecretService/PutSecret": 1,
      "/enactr.v1.RunService/UnblockAction": 1,
      "/enactr.runtime.v1.ActionContextService/UploadActions": 1,
    });
  });
});

describe("Wire contract 4: Connect error mapping & redaction edge cases", () => {
  it("maps every Connect error code over the wire to the exact EnactrErrorCode and redacts tokens ending in '-'", async () => {
    const srv = await startLoopbackServer();
    const cases: Array<[number, string, EnactrErrorCode]> = [
      [401, "unauthenticated", "unauthenticated"],
      [403, "permission_denied", "permission_denied"],
      [404, "not_found", "not_found"],
      [400, "failed_precondition", "failed_precondition"],
      [400, "invalid_argument", "invalid_argument"],
      [429, "resource_exhausted", "resource_exhausted"],
      [503, "unavailable", "unavailable"],
      [504, "deadline_exceeded", "unavailable"],
      [500, "internal", "unknown"],
      [409, "already_exists", "unknown"],
      [501, "unimplemented", "unknown"],
    ];

    let activeCase: [number, string, EnactrErrorCode] = cases[0]!;
    // Use a mutation RPC so unavailable/unauthenticated doesn't retry (except 1 reactive refresh on unauthenticated)
    srv.onRpc("/enactr.v1.VariableService/DeleteVariable", (_req, res) => {
      const [httpStatus, connectCode] = activeCase;
      sendConnectError(
        res,
        httpStatus,
        connectCode,
        `failed with token=${RAW_API_TOKEN} jwt=${ACTION_JWT} auth=Bearer ${ACTION_JWT}`,
      );
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });

    for (const c of cases) {
      activeCase = c;
      const [, , expectedCode] = c;
      try {
        await client.variables.delete("REGION");
        expect.unreachable(`Expected EnactrError(${expectedCode})`);
      } catch (err) {
        expect(err).toBeInstanceOf(EnactrError);
        const enactrErr = err as EnactrError;
        expect(enactrErr.code).toBe(expectedCode);
        expect(enactrErr.message).not.toContain(RAW_API_TOKEN);
        expect(enactrErr.message).not.toContain(ACTION_JWT);
        expect(enactrErr.message).toContain("[REDACTED_TOKEN]");
        expect(enactrErr.message).toContain("[REDACTED_JWT]");
        expect(enactrErr.message).toContain("Bearer [REDACTED]");
      }
    }
  });

  it("redacts base64url tokens ending in '-', truncates nested details beyond depth 6, and handles circular objects", () => {
    const trailingDashJwt = "eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl-";
    const trailingDashApi = "en_api_secret_ending_dash-";
    const redacted = redactSensitiveText(`a=${trailingDashApi} b=${trailingDashJwt}`);
    expect(redacted).toBe("a=[REDACTED_TOKEN] b=[REDACTED_JWT]");
    expect(redacted).not.toContain("-");

    // Deeply nested object (>6 levels) must truncate rather than leak raw values
    const deep = {
      l1: {
        l2: {
          l3: {
            l4: {
              l5: {
                l6: {
                  l7: {
                    secret: "super-secret-at-depth-8",
                    raw: trailingDashApi,
                  },
                },
              },
            },
          },
        },
      },
    };
    const sanitizedDeep = sanitizeErrorDetails(deep);
    const serialized = JSON.stringify(sanitizedDeep);
    expect(serialized).not.toContain("super-secret-at-depth-8");
    expect(serialized).not.toContain(trailingDashApi);
    expect(serialized).toContain("[TRUNCATED]");

    // Circular object does not stack overflow
    const circular: Record<string, unknown> = { ok: "yes", apiToken: trailingDashApi };
    circular["self"] = circular;
    const sanitizedCirc = sanitizeErrorDetails(circular) as Record<string, unknown>;
    expect(sanitizedCirc["apiToken"]).toBe("[REDACTED]");
    expect(sanitizedCirc["self"]).toBe("[CIRCULAR]");
  });
});

describe("Wire contract 5: Lazy pagination across flows, runs, and secret events", () => {
  it("flows.iterate and runs.iterate walk page_token lazily and stop fetching on early break", async () => {
    const srv = await startLoopbackServer();
    const flowTokensSeen: string[] = [];
    const runTokensSeen: string[] = [];

    srv.onRpc("/enactr.v1.FlowService/ListFlows", (req, res) => {
      const parsed = decodeProto(proto.ListFlowsRequestSchema, req.body);
      flowTokensSeen.push(parsed.pageToken);
      if (parsed.pageToken === "") {
        sendProto(res, proto.ListFlowsResponseSchema, {
          flows: [sampleFlowInit("enactr://ops/f1", "f1"), sampleFlowInit("enactr://ops/f2", "f2")],
          nextPageToken: "page-2",
          totalCount: 5,
        });
      } else if (parsed.pageToken === "page-2") {
        sendProto(res, proto.ListFlowsResponseSchema, {
          flows: [sampleFlowInit("enactr://ops/f3", "f3"), sampleFlowInit("enactr://ops/f4", "f4")],
          nextPageToken: "page-3",
          totalCount: 5,
        });
      } else {
        sendProto(res, proto.ListFlowsResponseSchema, {
          flows: [sampleFlowInit("enactr://ops/f5", "f5")],
          nextPageToken: "",
          totalCount: 5,
        });
      }
    });

    srv.onRpc("/enactr.v1.RunService/ListRuns", (req, res) => {
      const parsed = decodeProto(proto.ListRunsRequestSchema, req.body);
      runTokensSeen.push(parsed.pageToken);
      if (parsed.pageToken === "") {
        sendProto(res, proto.ListRunsResponseSchema, {
          runs: [sampleRunInit({ id: "r1", number: 1 }), sampleRunInit({ id: "r2", number: 2 })],
          nextPageToken: "r-page-2",
        });
      } else {
        sendProto(res, proto.ListRunsResponseSchema, {
          runs: [sampleRunInit({ id: "r3", number: 3 })],
          nextPageToken: "r-page-3",
        });
      }
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });

    // Break after 3rd flow -> only fetches page 1 and page 2, never page 3!
    const collectedFlows: string[] = [];
    for await (const f of client.flows.iterate({ pageSize: 2 })) {
      collectedFlows.push(f.id);
      if (collectedFlows.length === 3) break;
    }
    expect(collectedFlows).toEqual(["f1", "f2", "f3"]);
    expect(flowTokensSeen).toEqual(["", "page-2"]);

    // Break after 1st run -> only fetches page 1!
    const collectedRuns: string[] = [];
    for await (const r of client.runs.iterate({ flowRef: "enactr://ops/f1", pageSize: 2 })) {
      collectedRuns.push(r.id);
      if (collectedRuns.length === 1) break;
    }
    expect(collectedRuns).toEqual(["r1"]);
    expect(runTokensSeen).toEqual([""]);
  });

  it("secrets.iterateEvents walks descending before_id, stops on early break, sanitizes pageSize, and guards non-decreasing cursors", async () => {
    const srv = await startLoopbackServer();
    const seenRequests: Array<{ limit: number; beforeId: bigint }> = [];
    let mode: "descending" | "stuck-cursor" = "descending";

    srv.onRpc("/enactr.v1.SecretService/ListSecretEvents", (req, res) => {
      const parsed = decodeProto(proto.ListSecretEventsRequestSchema, req.body);
      seenRequests.push({ limit: parsed.limit, beforeId: parsed.beforeId });

      if (mode === "stuck-cursor") {
        // Server returns a full page whose lastId does not decrease -> SDK must terminate safely
        sendProto(res, proto.ListSecretEventsResponseSchema, {
          events: [
            { id: 100n, eventType: "put", secretNames: ["A"], createdAt: TS_1 },
            { id: 100n, eventType: "put", secretNames: ["A"], createdAt: TS_1 },
          ],
        });
        return;
      }

      if (parsed.beforeId === 0n) {
        sendProto(res, proto.ListSecretEventsResponseSchema, {
          events: [
            { id: 500n, eventType: "put", secretNames: ["A"], createdAt: TS_2 },
            { id: 400n, eventType: "put", secretNames: ["A"], createdAt: TS_1 },
          ],
        });
      } else if (parsed.beforeId === 400n) {
        sendProto(res, proto.ListSecretEventsResponseSchema, {
          events: [
            { id: 300n, eventType: "delete", secretNames: ["A"], createdAt: TS_1 },
            { id: 200n, eventType: "put", secretNames: ["A"], createdAt: TS_1 },
          ],
        });
      } else {
        sendProto(res, proto.ListSecretEventsResponseSchema, {
          events: [{ id: 100n, eventType: "put", secretNames: ["A"], createdAt: TS_1 }],
        });
      }
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });

    // 1. Full descending walk with fractional pageSize (2.9 -> 2)
    const allIds: bigint[] = [];
    for await (const ev of client.secrets.iterateEvents({ pageSize: 2.9 })) {
      allIds.push(ev.id);
    }
    expect(allIds).toEqual([500n, 400n, 300n, 200n, 100n]);
    expect(seenRequests).toEqual([
      { limit: 2, beforeId: 0n },
      { limit: 2, beforeId: 400n },
      { limit: 2, beforeId: 200n },
    ]);

    // 2. Early break after 2 items -> only 1 page fetched, invalid pageSize (-5) falls back to 50
    seenRequests.length = 0;
    const partialIds: bigint[] = [];
    for await (const ev of client.secrets.iterateEvents({ pageSize: -5 })) {
      partialIds.push(ev.id);
      if (partialIds.length === 2) break;
    }
    expect(partialIds).toEqual([500n, 400n]);
    expect(seenRequests).toEqual([{ limit: 50, beforeId: 0n }]);

    // 3. Non-decreasing cursor terminates cleanly without infinite loop
    seenRequests.length = 0;
    mode = "stuck-cursor";
    const stuckIds: bigint[] = [];
    for await (const ev of client.secrets.iterateEvents({ pageSize: 2 })) {
      stuckIds.push(ev.id);
    }
    expect(stuckIds).toEqual([100n, 100n, 100n, 100n]);
    expect(seenRequests).toEqual([
      { limit: 2, beforeId: 0n },
      { limit: 2, beforeId: 100n },
    ]);
  });
});

describe("Wire contract 6: Adaptive runs.wait() transitions, callbacks, stopOnBlocked, timeoutMs & AbortSignal", () => {
  it("tracks queued -> blocked -> succeeded transitions, fires onUpdate/onBlockedAction once per UUID, and caps jitter by maxPollIntervalMs", async () => {
    const srv = await startLoopbackServer();
    let poll = 0;
    const sleeps: number[] = [];
    let nowMs = 10_000;

    srv.onRpc("/enactr.v1.RunService/GetRun", (_req, res) => {
      poll += 1;
      if (poll === 1) {
        sendProto(res, proto.GetRunResponseSchema, {
          run: sampleRunInit({ state: "queued", isTerminal: false }),
          graph: { entries: [] },
        });
      } else if (poll === 2 || poll === 3) {
        // Two consecutive polls with identical blocked state -> onUpdate & onBlockedAction must NOT fire twice!
        sendProto(res, proto.GetRunResponseSchema, {
          run: sampleRunInit({ state: "running", isTerminal: false }),
          graph: {
            entries: [
              {
                kind: proto.ActionGraphEntryKind.ACTION,
                action: sampleActionInit({ id: "blk-uuid-1", state: "blocked" }),
              },
            ],
          },
        });
      } else {
        sendProto(res, proto.GetRunResponseSchema, {
          run: sampleRunInit({ state: "succeeded", isTerminal: true }),
          graph: {
            entries: [
              {
                kind: proto.ActionGraphEntryKind.ACTION,
                action: sampleActionInit({ id: "blk-uuid-1", state: "succeeded", isTerminal: true }),
              },
            ],
          },
        });
      }
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      clock: {
        now: () => nowMs,
        sleep: async (ms) => {
          sleeps.push(ms);
          nowMs += ms;
        },
        // Max positive jitter (+20%) to verify clamp never exceeds maxPollIntervalMs
        random: () => 1.0,
      },
      env: {},
    });

    const updates: string[] = [];
    const blockedIds: string[] = [];

    const finalSnap = await client.runs.wait("enactr://ops/release", 7, {
      maxPollIntervalMs: 500,
      onUpdate: (snap) => {
        updates.push(snap.run.state);
      },
      onBlockedAction: (action) => {
        blockedIds.push(action.id);
      },
    });

    expect(finalSnap.run.state).toBe("succeeded");
    expect(finalSnap.run.isTerminal).toBe(true);
    expect(updates).toEqual(["queued", "running", "succeeded"]);
    expect(blockedIds).toEqual(["blk-uuid-1"]);
    expect(sleeps).toHaveLength(3);
    for (const delay of sleeps) {
      expect(delay).toBeLessThanOrEqual(500);
    }
  });

  it("stopOnBlocked returns on both run-level untrusted PR block and action-level block", async () => {
    const srv = await startLoopbackServer();
    let mode: "run-blocked" | "action-blocked" = "run-blocked";

    srv.onRpc("/enactr.v1.RunService/GetRun", (_req, res) => {
      if (mode === "run-blocked") {
        sendProto(res, proto.GetRunResponseSchema, {
          run: sampleRunInit({ state: "blocked", trusted: false, isTerminal: false }),
          graph: { entries: [] },
        });
      } else {
        sendProto(res, proto.GetRunResponseSchema, {
          run: sampleRunInit({ state: "running", trusted: true, isTerminal: false }),
          graph: {
            entries: [
              {
                kind: proto.ActionGraphEntryKind.ACTION,
                action: sampleActionInit({ id: "gate-1", state: "blocked" }),
              },
            ],
          },
        });
      }
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });

    const runBlocked = await client.runs.wait("enactr://ops/release", 7, { stopOnBlocked: true });
    expect(runBlocked.run.state).toBe("blocked");
    expect(runBlocked.run.trusted).toBe(false);

    mode = "action-blocked";
    const actionBlocked = await client.runs.wait("enactr://ops/release", 7, { stopOnBlocked: true });
    expect(actionBlocked.run.state).toBe("running");
    expect(actionBlocked.graph.entries[0]?.action?.state).toBe("blocked");
  });

  it("enforces total wall-clock timeoutMs on a non-terminal run and cancels promptly on AbortSignal", async () => {
    const srv = await startLoopbackServer();

    srv.onRpc("/enactr.v1.RunService/GetRun", (_req, res) => {
      sendProto(res, proto.GetRunResponseSchema, {
        run: sampleRunInit({ state: "running", isTerminal: false }),
        graph: { entries: [] },
      });
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      env: {},
    });

    // 1. Total timeoutMs times out a perpetually-running run within bounded wall-clock time
    const start = Date.now();
    await expect(
      client.runs.wait("enactr://ops/release", 7, { timeoutMs: 120, maxPollIntervalMs: 40 }),
    ).rejects.toSatisfy((err: unknown) => isEnactrError(err, "unavailable"));
    const elapsed = Date.now() - start;
    expect(elapsed).toBeGreaterThanOrEqual(100);
    expect(elapsed).toBeLessThan(1_000);

    // 2. AbortSignal cancels promptly during poll sleep
    const ac = new AbortController();
    setTimeout(() => ac.abort(new DOMException("user canceled wait", "AbortError")), 40);
    const abortStart = Date.now();
    await expect(
      client.runs.wait("enactr://ops/release", 7, { signal: ac.signal, maxPollIntervalMs: 5_000 }),
    ).rejects.toMatchObject({ name: "AbortError" });
    expect(Date.now() - abortStart).toBeLessThan(500);
  });
});

describe("Wire contract 7: Full service round-trips (flows, runs, metadata tri-state scope, secrets, variables, raw)", () => {
  it("round-trips flows, runs, metadata (omitted vs '' vs 'staging' scope), secrets, variables, and raw clients", async () => {
    const srv = await startLoopbackServer();

    // Flows
    srv.onRpc("/enactr.v1.FlowService/GetFlow", (req, res) => {
      const p = decodeProto(proto.GetFlowRequestSchema, req.body);
      sendProto(res, proto.GetFlowResponseSchema, { flow: sampleFlowInit(p.flowRef) });
    });
    srv.onRpc("/enactr.v1.FlowService/PutFlow", (req, res) => {
      const p = decodeProto(proto.PutFlowRequestSchema, req.body);
      expect(p.content).toContain("echo hello");
      sendProto(res, proto.PutFlowResponseSchema, { flow: sampleFlowInit(p.flowRef), sha: "sha-put-1" });
    });
    srv.onRpc("/enactr.v1.FlowService/GetFlowSource", (_req, res) => {
      sendProto(res, proto.GetFlowSourceResponseSchema, { content: "actions:\n  - command: echo hi\n", sha: "sha-src-1" });
    });
    srv.onRpc("/enactr.v1.FlowService/DisableFlow", (req, res) => {
      const p = decodeProto(proto.DisableFlowRequestSchema, req.body);
      sendProto(res, proto.DisableFlowResponseSchema, { flow: { ...sampleFlowInit(p.flowRef), state: "disabled" } });
    });
    srv.onRpc("/enactr.v1.FlowService/EnableFlow", (req, res) => {
      const p = decodeProto(proto.EnableFlowRequestSchema, req.body);
      sendProto(res, proto.EnableFlowResponseSchema, { flow: { ...sampleFlowInit(p.flowRef), state: "active" } });
    });
    srv.onRpc("/enactr.v1.FlowService/DeleteFlow", (_req, res) => {
      sendProto(res, proto.DeleteFlowResponseSchema, {});
    });

    // Runs
    srv.onRpc("/enactr.v1.RunService/CreateRun", (req, res) => {
      const p = decodeProto(proto.CreateRunRequestSchema, req.body);
      expect(p.inputs).toEqual({ env: "prod" });
      sendProto(res, proto.CreateRunResponseSchema, { run: sampleRunInit({ inputs: p.inputs }) });
    });
    srv.onRpc("/enactr.v1.RunService/GetDispatchInputs", (_req, res) => {
      sendProto(res, proto.GetDispatchInputsResponseSchema, {
        ref: "refs/heads/main",
        refType: "branch",
        sha: "deadbeef",
        inputs: [{ name: "env", type: "choice", required: true, default: "staging", options: ["staging", "prod"] }],
      });
    });
    srv.onRpc("/enactr.v1.RunService/CancelRun", (_req, res) => {
      sendProto(res, proto.CancelRunResponseSchema, { run: sampleRunInit({ state: "canceled", isTerminal: true }) });
    });
    srv.onRpc("/enactr.v1.RunService/RetryRun", (req, res) => {
      const p = decodeProto(proto.RetryRunRequestSchema, req.body);
      expect(p.failedOnly).toBe(true);
      sendProto(res, proto.RetryRunResponseSchema, { run: sampleRunInit({ attempt: 2 }) });
    });
    srv.onRpc("/enactr.v1.RunService/ApproveRun", (req, res) => {
      const p = decodeProto(proto.ApproveRunRequestSchema, req.body);
      expect(p.runRef).toBe("enactr://ops/release#7");
      sendProto(res, proto.ApproveRunResponseSchema, { run: sampleRunInit({ trusted: true }) });
    });
    srv.onRpc("/enactr.v1.RunService/UnblockAction", (req, res) => {
      const p = decodeProto(proto.UnblockActionRequestSchema, req.body);
      expect(p.fields).toEqual({ ticket: "CHG-9" });
      sendProto(res, proto.UnblockActionResponseSchema, { action: sampleActionInit({ id: p.actionId, state: "succeeded" }) });
    });
    srv.onRpc("/enactr.v1.RunService/SetMetaData", (_req, res) => {
      sendProto(res, proto.SetMetaDataResponseSchema, {});
    });
    srv.onRpc("/enactr.v1.RunService/GetMetaData", (_req, res) => {
      sendProto(res, proto.GetMetaDataResponseSchema, { value: "meta-val" });
    });
    srv.onRpc("/enactr.v1.RunService/CreateAnnotation", (req, res) => {
      const p = decodeProto(proto.CreateAnnotationRequestSchema, req.body);
      sendProto(res, proto.CreateAnnotationResponseSchema, {
        annotation: { id: "ann-1", runId: p.runId, actionId: p.actionId, style: p.style, body: p.body, createdAt: TS_1 },
      });
    });

    // Metadata with wire-level tri-state optional scope verification
    const getScopesOnWire: Array<string | undefined> = [];
    const listScopesOnWire: Array<string | undefined> = [];
    const deleteScopesOnWire: Array<string | undefined> = [];

    srv.onRpc("/enactr.v1.MetadataService/GetMetadata", (req, res) => {
      const p = decodeProto(proto.GetMetadataRequestSchema, req.body);
      getScopesOnWire.push(p.scope);
      sendProto(res, proto.GetMetadataResponseSchema, {
        metadata: { flowId: "flow-1", scope: p.scope ?? "", key: p.key, value: `val:${p.scope ?? "<omitted>"}` },
      });
    });
    srv.onRpc("/enactr.v1.MetadataService/ListMetadata", (req, res) => {
      const p = decodeProto(proto.ListMetadataRequestSchema, req.body);
      listScopesOnWire.push(p.scope);
      sendProto(res, proto.ListMetadataResponseSchema, {
        metadata: [{ flowId: "flow-1", scope: p.scope ?? "", key: "k1", value: "v1" }],
      });
    });
    srv.onRpc("/enactr.v1.MetadataService/DeleteMetadata", (req, res) => {
      const p = decodeProto(proto.DeleteMetadataRequestSchema, req.body);
      deleteScopesOnWire.push(p.scope);
      sendProto(res, proto.DeleteMetadataResponseSchema, {});
    });

    // Secrets
    srv.onRpc("/enactr.v1.SecretService/PutSecret", (req, res) => {
      const p = decodeProto(proto.PutSecretRequestSchema, req.body);
      expect(new TextDecoder().decode(p.value)).toBe("s3cr3t-value");
      sendProto(res, proto.PutSecretResponseSchema, {
        secret: { id: "sec-1", name: p.name, workspaceId: "ws-1", createdBy: "u-1", createdAt: TS_1, updatedAt: TS_2 },
      });
    });
    srv.onRpc("/enactr.v1.SecretService/ListSecrets", (_req, res) => {
      sendProto(res, proto.ListSecretsResponseSchema, {
        secrets: [{ id: "sec-1", name: "API_SECRET", workspaceId: "ws-1", createdBy: "u-1" }],
      });
    });
    srv.onRpc("/enactr.v1.SecretService/DeleteSecret", (_req, res) => {
      sendProto(res, proto.DeleteSecretResponseSchema, {});
    });

    // Variables
    srv.onRpc("/enactr.v1.VariableService/PutVariable", (req, res) => {
      const p = decodeProto(proto.PutVariableRequestSchema, req.body);
      sendProto(res, proto.PutVariableResponseSchema, {
        variable: { id: "var-1", name: p.name, value: p.value, workspaceId: "ws-1", createdBy: "u-1" },
      });
    });
    srv.onRpc("/enactr.v1.VariableService/GetVariable", (req, res) => {
      const p = decodeProto(proto.GetVariableRequestSchema, req.body);
      sendProto(res, proto.GetVariableResponseSchema, {
        variable: { id: "var-1", name: p.name, value: "us-east-1", workspaceId: "ws-1", createdBy: "u-1" },
      });
    });
    srv.onRpc("/enactr.v1.VariableService/ListVariables", (_req, res) => {
      sendProto(res, proto.ListVariablesResponseSchema, {
        variables: [{ id: "var-1", name: "REGION", value: "us-east-1", workspaceId: "ws-1", createdBy: "u-1" }],
      });
    });
    srv.onRpc("/enactr.v1.VariableService/DeleteVariable", (_req, res) => {
      sendProto(res, proto.DeleteVariableResponseSchema, {});
    });

    const client = createEnactrClient({
      serverUrl: srv.url,
      apiToken: RAW_API_TOKEN,
      workspace: "acme-prod",
      env: {},
    });

    // Flows round-trip (including Flow builder instance passed to put)
    const flowDef = new Flow({ name: "Wire Flow", actions: [commandAction({ key: "step", command: "echo hello" })] });
    const putFlow = await client.flows.put("enactr://ops/release", flowDef);
    expect(putFlow.sha).toBe("sha-put-1");
    expect((await client.flows.get("enactr://ops/release")).id).toBe("flow-1");
    expect((await client.flows.getSource("enactr://ops/release")).sha).toBe("sha-src-1");
    expect((await client.flows.disable("enactr://ops/release", "maint")).state).toBe("disabled");
    expect((await client.flows.enable("enactr://ops/release")).state).toBe("active");
    await client.flows.delete("enactr://ops/release");

    // Runs round-trip
    expect((await client.runs.create({ flowRef: "enactr://ops/release", inputs: { env: "prod" } })).number).toBe(7);
    expect((await client.runs.getDispatchInputs("enactr://ops/release", "main")).inputs[0]?.name).toBe("env");
    expect((await client.runs.cancel("enactr://ops/release", 7)).state).toBe("canceled");
    expect((await client.runs.retry("enactr://ops/release", 7, { failedOnly: true })).attempt).toBe(2);
    expect((await client.runs.approve("enactr://ops/release#7")).trusted).toBe(true);
    expect((await client.runs.unblock("act-1", { fields: { ticket: "CHG-9" } })).state).toBe("succeeded");
    await client.runs.setMetadata("run-1", "k", "v");
    expect(await client.runs.getMetadata("run-1", "k")).toBe("meta-val");
    expect((await client.runs.annotate({ runId: "run-1", style: "warning", body: "heads up" })).id).toBe("ann-1");

    // Metadata tri-state scope round-trip: omitted vs "" vs "staging"
    expect((await client.metadata.get("enactr://ops/release", "release.digest")).value).toBe("val:<omitted>");
    expect((await client.metadata.get("enactr://ops/release", "release.digest", { scope: "" })).value).toBe("val:");
    expect((await client.metadata.get("enactr://ops/release", "release.digest", { scope: "staging" })).value).toBe(
      "val:staging",
    );
    expect(getScopesOnWire).toEqual([undefined, "", "staging"]);

    await client.metadata.list("enactr://ops/release");
    await client.metadata.list("enactr://ops/release", { scope: "" });
    await client.metadata.list("enactr://ops/release", { scope: "staging" });
    expect(listScopesOnWire).toEqual([undefined, "", "staging"]);

    await client.metadata.delete("enactr://ops/release", "release.digest");
    await client.metadata.delete("enactr://ops/release", "release.digest", { scope: "" });
    await client.metadata.delete("enactr://ops/release", "release.digest", { scope: "staging" });
    expect(deleteScopesOnWire).toEqual([undefined, "", "staging"]);

    // Secrets round-trip
    expect((await client.secrets.put("API_SECRET", "s3cr3t-value")).name).toBe("API_SECRET");
    expect((await client.secrets.list())[0]?.name).toBe("API_SECRET");
    await client.secrets.delete("API_SECRET");

    // Variables round-trip
    expect((await client.variables.put("REGION", "us-east-1")).value).toBe("us-east-1");
    expect((await client.variables.get("REGION")).value).toBe("us-east-1");
    expect((await client.variables.list())[0]?.name).toBe("REGION");
    await client.variables.delete("REGION");

    // Raw Layer 1 client round-trip (shares auth & workspace headers)
    const rawRes = await client.raw.flow.getFlow({ flowRef: "enactr://ops/raw-call" });
    expect(rawRes.flow?.flowRef).toBe("enactr://ops/raw-call");
  });
});
