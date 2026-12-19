import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { inspect } from "node:util";
import { describe, expect, it } from "vitest";
import { ActionContext, EnactrError, isEnactrError, type EnactrErrorCode } from "../src/action.js";
import { commandAction, groupAction } from "../src/flow/index.js";

const ACTION_TOKEN = "eyJhbGciOiJFUzI1NiJ9.eyJzdWIiOiJhY3QtNzcifQ.c2VjcmV0X2FjdGlvbl9zaWc";

function expectConfigError(fn: () => unknown): EnactrError {
  try {
    fn();
  } catch (err) {
    expect(err).toBeInstanceOf(EnactrError);
    expect(isEnactrError(err, "config")).toBe(true);
    return err as EnactrError;
  }
  expect.unreachable("Expected EnactrError('config')");
}

async function expectAsyncError(fn: () => Promise<unknown>, code: EnactrErrorCode): Promise<EnactrError> {
  try {
    await fn();
  } catch (err) {
    expect(err).toBeInstanceOf(EnactrError);
    expect(isEnactrError(err, code)).toBe(true);
    return err as EnactrError;
  }
  expect.unreachable(`Expected async EnactrError('${code}')`);
}

describe("ActionContext.fromEnv() environment parsing & contracts (zero-mock)", () => {
  it("parses all 18 ENACTR_* environment variables cleanly", () => {
    const env: Record<string, string> = {
      ENACTR_URL: "https://api.enactr.io/",
      ENACTR_ACTION_TOKEN: ACTION_TOKEN,
      ENACTR_RUN_ID: "run-9901",
      ENACTR_RUN_NUMBER: "42",
      ENACTR_RUN_ATTEMPT: "2",
      ENACTR_ACTION_ID: "act-7701",
      ENACTR_ACTION_KEY: "deploy-prod",
      ENACTR_FLOW_ID: "flow-123",
      ENACTR_FLOW_REF: "acme/payments/.enactr/flows/release.yaml@refs/heads/main",
      ENACTR_WORKSPACE: "acme-prod",
      ENACTR_COMMIT: "0123456789abcdef0123456789abcdef01234567",
      ENACTR_BRANCH: "main",
      ENACTR_TAG: "v1.2.3",
      ENACTR_PR_NUMBER: "128",
      ENACTR_TRUSTED: "true",
      ENACTR_CACHE_DIR: "/var/cache/enactr",
      ENACTR_INPUTS: JSON.stringify({ environment: "production", retries: 3, dryRun: false, empty: null }),
      ENACTR_UNBLOCK_INPUTS: JSON.stringify({ change_ticket: "CHG-4242", confirmed: true }),
    };

    const ctx = ActionContext.fromEnv({ env });

    expect(ctx.toJSON()["serverUrl"]).toBe("https://api.enactr.io");
    expect(ctx.runId).toBe("run-9901");
    expect(ctx.runNumber).toBe(42);
    expect(ctx.runAttempt).toBe(2);
    expect(ctx.actionId).toBe("act-7701");
    expect(ctx.actionKey).toBe("deploy-prod");
    expect(ctx.flowId).toBe("flow-123");
    expect(ctx.flowRef).toBe("acme/payments/.enactr/flows/release.yaml@refs/heads/main");
    expect(ctx.workspace).toBe("acme-prod");
    expect(ctx.commit).toBe("0123456789abcdef0123456789abcdef01234567");
    expect(ctx.sha).toBe("0123456789abcdef0123456789abcdef01234567");
    expect(ctx.branch).toBe("main");
    expect(ctx.refName).toBe("main");
    expect(ctx.tag).toBe("v1.2.3");
    expect(ctx.pullRequest).toBe(128);
    expect(ctx.trusted).toBe(true);
    expect(ctx.cacheDir).toBe("/var/cache/enactr");
    expect(ctx.inputs).toEqual({
      environment: "production",
      retries: "3",
      dryRun: "false",
      empty: "",
    });
    expect(ctx.unblockInputs).toEqual({
      change_ticket: "CHG-4242",
      confirmed: "true",
    });
  });

  it("handles optional defaults, boolean variants, and alias env precedence", () => {
    const minimal = ActionContext.fromEnv({
      env: {
        ENACTR_URL: "http://127.0.0.1:8080",
        ENACTR_ACTION_TOKEN: ACTION_TOKEN,
      },
    });
    expect(minimal.runId).toBe("");
    expect(minimal.runNumber).toBe(0);
    expect(minimal.runAttempt).toBe(0);
    expect(minimal.workspace).toBeUndefined();
    expect(minimal.tag).toBeUndefined();
    expect(minimal.pullRequest).toBeUndefined();
    expect(minimal.trusted).toBeUndefined();
    expect(minimal.cacheDir).toBeUndefined();
    expect(minimal.inputs).toEqual({});
    expect(minimal.unblockInputs).toEqual({});

    // Whitespace-only ENACTR_SERVER_URL / ENACTR_REF_NAME fall back to aliases; ENACTR_SHA / ENACTR_PULL_REQUEST take precedence
    const precedence = ActionContext.fromEnv({
      env: {
        ENACTR_SERVER_URL: "   ",
        ENACTR_URL: "http://[::1]:8080/",
        ENACTR_ACTION_TOKEN: ACTION_TOKEN,
        ENACTR_SHA: "sha-primary",
        ENACTR_COMMIT: "sha-fallback",
        ENACTR_REF_NAME: "   ",
        ENACTR_BRANCH: "main",
        ENACTR_WORKSPACE: "  ",
        ENACTR_PULL_REQUEST: "55",
        ENACTR_PR_NUMBER: "12",
        ENACTR_TRUSTED: "false",
        ENACTR_PARALLEL_JOB: "2",
        ENACTR_PARALLEL_JOB_COUNT: "4",
      },
    });
    expect(precedence.toJSON()["serverUrl"]).toBe("http://[::1]:8080");
    expect(precedence.commit).toBe("sha-primary");
    expect(precedence.branch).toBe("main");
    expect(precedence.workspace).toBeUndefined();
    expect(precedence.pullRequest).toBe(55);
    expect(precedence.trusted).toBe(false);
    expect(precedence.parallelJob).toBe(2);
    expect(precedence.parallelJobCount).toBe(4);

    for (const [raw, expected] of [
      ["1", true],
      ["yes", true],
      ["TRUE", true],
      ["0", false],
      ["no", false],
      ["FALSE", false],
    ] as const) {
      const ctx = ActionContext.fromEnv({
        env: { ENACTR_URL: "http://localhost:8080", ENACTR_ACTION_TOKEN: ACTION_TOKEN, ENACTR_TRUSTED: raw },
      });
      expect(ctx.trusted).toBe(expected);
    }
  });

  it("rejects missing required env vars, dual tokens, and non-loopback http:// URLs", () => {
    // Missing action token
    expectConfigError(() => ActionContext.fromEnv({ env: { ENACTR_URL: "https://api.enactr.io" } }));
    expectConfigError(() =>
      ActionContext.fromEnv({ env: { ENACTR_URL: "https://api.enactr.io", ENACTR_ACTION_TOKEN: "   " } }),
    );

    // Missing URL
    expectConfigError(() => ActionContext.fromEnv({ env: { ENACTR_ACTION_TOKEN: ACTION_TOKEN } }));

    // Mutual exclusion with ENACTR_TOKEN
    expectConfigError(() =>
      ActionContext.fromEnv({
        env: {
          ENACTR_URL: "https://api.enactr.io",
          ENACTR_TOKEN: "en_api_dual_token",
          ENACTR_ACTION_TOKEN: ACTION_TOKEN,
        },
      }),
    );

    // Non-loopback http:// rejected unless allowInsecureHttp: true
    expectConfigError(() =>
      ActionContext.fromEnv({
        env: { ENACTR_URL: "http://api.enactr.io", ENACTR_ACTION_TOKEN: ACTION_TOKEN },
      }),
    );
    const insecureAllowed = ActionContext.fromEnv({
      env: { ENACTR_URL: "http://api.enactr.io", ENACTR_ACTION_TOKEN: ACTION_TOKEN },
      allowInsecureHttp: true,
    });
    expect(insecureAllowed.toJSON()["serverUrl"]).toBe("http://api.enactr.io");
  });

  it("rejects malformed JSON in ENACTR_INPUTS and ENACTR_UNBLOCK_INPUTS", () => {
    const base = { ENACTR_URL: "https://api.enactr.io", ENACTR_ACTION_TOKEN: ACTION_TOKEN };
    for (const key of ["ENACTR_INPUTS", "ENACTR_UNBLOCK_INPUTS"] as const) {
      expectConfigError(() => ActionContext.fromEnv({ env: { ...base, [key]: "{not-valid-json" } }));
      expectConfigError(() => ActionContext.fromEnv({ env: { ...base, [key]: '["array","not","object"]' } }));
      expectConfigError(() => ActionContext.fromEnv({ env: { ...base, [key]: '"just-a-string"' } }));
      expectConfigError(() => ActionContext.fromEnv({ env: { ...base, [key]: "123" } }));
    }
  });

  it("rejects invalid integers and invalid boolean values in env vars", () => {
    const base = { ENACTR_URL: "https://api.enactr.io", ENACTR_ACTION_TOKEN: ACTION_TOKEN };
    const intKeys = [
      "ENACTR_RUN_NUMBER",
      "ENACTR_RUN_ATTEMPT",
      "ENACTR_PR_NUMBER",
      "ENACTR_PULL_REQUEST",
      "ENACTR_PARALLEL_JOB",
      "ENACTR_PARALLEL_JOB_COUNT",
    ] as const;

    for (const key of intKeys) {
      for (const bad of ["abc", "12abc", "3.14", "1e5"]) {
        expectConfigError(() => ActionContext.fromEnv({ env: { ...base, [key]: bad } }));
      }
    }

    expectConfigError(() => ActionContext.fromEnv({ env: { ...base, ENACTR_TRUSTED: "maybe" } }));
  });

  it("never leaks ENACTR_ACTION_TOKEN via toString, toJSON, or util.inspect", () => {
    const ctx = ActionContext.fromEnv({
      env: {
        ENACTR_URL: "https://api.enactr.io",
        ENACTR_ACTION_TOKEN: ACTION_TOKEN,
        ENACTR_RUN_ID: "run-1",
        ENACTR_ACTION_ID: "act-1",
      },
    });

    for (const repr of [String(ctx), JSON.stringify(ctx), inspect(ctx)]) {
      expect(repr).not.toContain(ACTION_TOKEN);
      expect(repr).toContain("[REDACTED]");
    }
  });

  it("enforces pure local validation on setFlowMetadata, getFlowMetadata, and uploadActions (zero network)", async () => {
    const ctx = ActionContext.fromEnv({
      env: {
        ENACTR_URL: "https://api.enactr.io",
        ENACTR_ACTION_TOKEN: ACTION_TOKEN,
        ENACTR_RUN_ID: "run-1",
        ENACTR_ACTION_ID: "act-1",
      },
    });

    // Metadata key & value bounds
    await expectAsyncError(() => ctx.setFlowMetadata("", "ok"), "invalid_argument");
    await expectAsyncError(() => ctx.setFlowMetadata("-bad-key", "ok"), "invalid_argument");
    await expectAsyncError(() => ctx.setFlowMetadata("bad key", "ok"), "invalid_argument");
    await expectAsyncError(() => ctx.setFlowMetadata("valid.key", "x".repeat(32 * 1024 + 1)), "invalid_argument");
    await expectAsyncError(() => ctx.getFlowMetadata("-bad-key"), "invalid_argument");

    // uploadActions offline validation (Action[] and raw YAML string)
    await expectAsyncError(() => ctx.uploadActions([]), "flow_validation");
    await expectAsyncError(
      () =>
        ctx.uploadActions([
          commandAction({ key: "dup", command: "echo 1" }),
          commandAction({ key: "dup", command: "echo 2" }),
        ]),
      "flow_validation",
    );
    await expectAsyncError(
      () =>
        ctx.uploadActions([
          groupAction({
            key: "outer",
            group: "Outer",
            actions: [groupAction({ key: "inner", group: "Inner", actions: [commandAction({ command: "echo x" })] })],
          }),
        ]),
      "flow_validation",
    );
    await expectAsyncError(() => ctx.uploadActions(""), "invalid_argument");
    await expectAsyncError(() => ctx.uploadActions("   \n\t  "), "invalid_argument");
  });

  it("reads real JSON event payload from ENACTR_EVENT_PATH and returns undefined when unset", async () => {
    const unset = ActionContext.fromEnv({
      env: { ENACTR_URL: "https://api.enactr.io", ENACTR_ACTION_TOKEN: ACTION_TOKEN },
    });
    expect(await unset.readEvent()).toBeUndefined();

    const dir = await mkdtemp(join(tmpdir(), "enactr-action-event-"));
    try {
      const eventFile = join(dir, "event.json");
      await writeFile(eventFile, JSON.stringify({ action: "opened", pull_request: { number: 7 } }), "utf8");
      const withEvent = ActionContext.fromEnv({
        env: {
          ENACTR_URL: "https://api.enactr.io",
          ENACTR_ACTION_TOKEN: ACTION_TOKEN,
          ENACTR_EVENT_PATH: eventFile,
        },
      });
      expect(await withEvent.readEvent<{ action: string; pull_request: { number: number } }>()).toEqual({
        action: "opened",
        pull_request: { number: 7 },
      });

      const ac = new AbortController();
      ac.abort(new DOMException("aborted readEvent", "AbortError"));
      await expect(withEvent.readEvent({ signal: ac.signal })).rejects.toMatchObject({ name: "AbortError" });
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });
});
