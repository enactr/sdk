import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";
import { describe, expect, it } from "vitest";
import { parse as parseYaml } from "yaml";
import {
  actionsToYaml,
  aiAction,
  blockAction,
  buildAction,
  commandAction,
  Flow,
  groupAction,
  helmAction,
  inputAction,
  isEnactrError,
  kustomizeAction,
  terraformAction,
  triggerAction,
  validateActions,
  waitAction,
} from "../src/flow/index.js";

const SDKS_ROOT = resolve(import.meta.dirname, "../..");
const flowSchema = JSON.parse(readFileSync(resolve(SDKS_ROOT, "schemas/flow.v1.schema.json"), "utf8"));
const actionsSchema = JSON.parse(readFileSync(resolve(SDKS_ROOT, "schemas/actions.v1.schema.json"), "utf8"));

const ajv = new Ajv2020({ strict: false, allErrors: true });
const validateFlowSchema = ajv.compile(flowSchema);
const validateActionsSchema = ajv.compile(actionsSchema);

function readGolden(relPath: string): unknown {
  return parseYaml(readFileSync(resolve(SDKS_ROOT, "conformance/fixtures", relPath), "utf8"));
}

function expectValidationError(fn: () => void, label?: string): void {
  try {
    fn();
    expect.unreachable(`expected EnactrError(flow_validation)${label ? ` for ${label}` : ""}`);
  } catch (err) {
    expect(isEnactrError(err, "flow_validation"), `${label ?? "validation"}: got ${String(err)}`).toBe(true);
  }
}

describe("Golden fixture YAML AST equivalence & JSON Schema compliance", () => {
  it("emits flows/complete-pipeline.yaml matching golden AST and flow.v1.schema.json", () => {
    const completePipeline = new Flow({
      name: "Complete Service Release",
      on: {
        push: { branches: ["main"] },
        schedule: [{ cron: "0 6 * * 1", timezone: "UTC" }],
      },
      inputs: {
        environment: {
          type: "choice",
          required: true,
          default: "staging",
          options: ["staging", "production"],
        },
      },
      uses: "alpine:3.21",
      env: { APP_ENV: "production" },
      agents: { pool: "ci" },
      secrets: { GHCR_TOKEN: "enactr://GHCR_TOKEN" },
      variables: { REGION: "us-east-1" },
      storage: {
        s3: [{ name: "artifacts", bucket: "acme-artifacts", region: "us-east-1", scope: "run" }],
      },
      cache: true,
      resources: {
        default: { cpu: "1", memory: "1Gi" },
        "build-large": { cpu: "4", memory: "8Gi" },
      },
      metadata: {
        base: { flow: "enactr://services/base", keys: ["release.digest"] },
      },
      concurrency: 2,
      notify: [
        {
          channel: "slack",
          on: ["failed", "recovered", "blocked"],
          slack: { channel: "#svc-payments", thread: true },
        },
      ],
      checkout: { depth: 1 },
      actions: [
        buildAction({
          key: "build-image",
          label: "Build service image",
          resources: "build-large",
          timeout: "30m",
          build: {
            context: ".",
            dockerfile: "Dockerfile",
            platforms: ["linux/amd64", "linux/arm64"],
            tags: ["ghcr.io/acme/payments:latest"],
            push: true,
            cache: "registry",
            provenance: "min",
            registry: { username: "acme-bot", password: "enactr://GHCR_TOKEN" },
          },
        }),
        groupAction({
          key: "quality",
          group: "Quality checks",
          dependsOn: ["build-image"],
          actions: [
            commandAction({
              key: "unit-test",
              label: "Run unit tests",
              command: ['echo "testing"'],
              retry: { automatic: [{ limit: 2, exitStatus: 2 }] },
            }),
            commandAction({
              key: "lint",
              label: "Run linter",
              command: 'echo "linting"',
              softFail: true,
            }),
          ],
        }),
        waitAction({ continueOnFailure: false }),
        terraformAction({
          key: "infra",
          label: "OpenTofu apply",
          agents: { cluster: "prod" },
          terraform: {
            engine: "opentofu",
            mode: "apply",
            approve: true,
            dir: "infra/payments/prod",
            outputs: ["endpoint_url"],
          },
        }),
        inputAction({
          key: "pci-gate",
          input: "PCI Change Control",
          dependsOn: ["infra"],
          prompt: "Provide an approved change ticket before deploying.",
          fields: {
            change_ticket: { type: "string", required: true, description: "CHG-XXXX" },
          },
          notify: [
            {
              channel: "slack",
              on: ["blocked"],
              title: "PCI approval required",
              slack: { channel: "#compliance-approvals", thread: true },
            },
          ],
        }),
        blockAction({
          key: "prod-confirm",
          block: "Confirm production rollout",
          dependsOn: ["pci-gate"],
        }),
        helmAction({
          key: "deploy-helm",
          label: "Deploy payments via Helm",
          dependsOn: ["prod-confirm"],
          agents: { cluster: "prod" },
          notify: [
            {
              channel: "prod-oncall",
              on: ["failed"],
              pagerduty: { severity: "critical", component: "payments" },
            },
          ],
          helm: {
            mode: "apply",
            release: "payments",
            chart: "./deploy/charts/payments",
            namespace: "prod",
            set: { "image.tag": "latest" },
            atomic: true,
            wait: true,
            test: true,
          },
        }),
        kustomizeAction({
          key: "deploy-kustomize",
          label: "Sync Kustomize overlay",
          dependsOn: ["deploy-helm"],
          agents: { cluster: "prod" },
          kustomize: {
            mode: "apply",
            path: "clusters/prod/payments",
            namespace: "prod",
            serverSide: true,
          },
        }),
        triggerAction({
          key: "notify-downstream",
          trigger: "enactr://ops/post-deploy",
          dependsOn: ["deploy-kustomize"],
          async: true,
          run: {
            branch: "main",
            metaData: { service: "payments" },
          },
        }),
      ],
    });

    const yamlText = completePipeline.toYaml();
    expect(yamlText).not.toContain("<<");
    const emitted = parseYaml(yamlText);
    expect(validateFlowSchema(emitted)).toBe(true);
    expect(validateFlowSchema.errors).toBeNull();
    expect(emitted).toEqual(readGolden("flows/complete-pipeline.yaml"));
  });

  it("emits flows/ai-soak-pipeline.yaml matching golden AST and flow.v1.schema.json", () => {
    const aiSoakPipeline = new Flow({
      name: "Canary AI Soak Release",
      on: { push: { branches: ["main"] } },
      actions: [
        helmAction({
          key: "deploy-canary",
          label: "Deploy canary",
          agents: { cluster: "canary" },
          helm: {
            mode: "apply",
            release: "payments-api",
            chart: "./deploy/charts/payments-api",
            namespace: "payments",
            atomic: true,
            wait: true,
          },
        }),
        aiAction({
          key: "ai-soak",
          label: "AI soak verification",
          dependsOn: ["deploy-canary"],
          agents: { cluster: "canary" },
          timeout: "15m",
          ai: {
            model: "anthropic/claude-sonnet-4-6",
            apiKey: "enactr://ANTHROPIC_API_KEY",
            mode: "read",
            namespaces: ["payments"],
            maxWait: "2m",
            context: { helm_revision: { fromMetadata: "helm.deploy-canary.revision" } },
            prompt: "Monitor payments-api in canary for 5 minutes and fail on restarts.",
          },
        }),
      ],
    });

    const yamlText = aiSoakPipeline.toYaml();
    expect(yamlText).not.toContain("<<");
    const emitted = parseYaml(yamlText);
    expect(validateFlowSchema(emitted)).toBe(true);
    expect(validateFlowSchema.errors).toBeNull();
    expect(emitted).toEqual(readGolden("flows/ai-soak-pipeline.yaml"));
  });

  it("emits actions/dynamic-splice.yaml matching golden AST and actions.v1.schema.json", () => {
    const yamlText = actionsToYaml([
      terraformAction({
        key: "infra",
        label: "OpenTofu payments (production)",
        agents: { cluster: "production" },
        secrets: { AWS_ACCESS_KEY_ID: "enactr://AWS_KEY", AWS_SECRET_ACCESS_KEY: "enactr://AWS_SECRET" },
        terraform: {
          engine: "opentofu",
          mode: "apply",
          approve: true,
          dir: "infra/payments/production",
        },
      }),
      commandAction({
        key: "migrate",
        label: "DB migrate payments (production)",
        dependsOn: ["infra"],
        agents: { cluster: "production" },
        secrets: { DATABASE_URL: "enactr://PRODUCTION_DATABASE_URL" },
        command: "./scripts/migrate.sh",
      }),
      blockAction({
        key: "prod-confirm",
        block: "Confirm payments production rollout",
        dependsOn: ["migrate"],
        notify: [
          {
            channel: "slack",
            on: ["blocked"],
            title: "Approve payments production rollout (v1.2.3)",
            slack: { channel: "#svc-payments-releases", thread: true },
          },
        ],
      }),
      helmAction({
        key: "deploy",
        label: "Deploy payments (production)",
        dependsOn: ["prod-confirm"],
        agents: { cluster: "production" },
        notify: [
          {
            channel: "prod-oncall",
            on: ["failed"],
            pagerduty: { severity: "critical", component: "payments" },
          },
        ],
        helm: {
          mode: "apply",
          release: "payments",
          chart: "./deploy/charts/payments",
          namespace: "production",
          set: { "image.tag": "v1.2.3" },
          atomic: true,
          wait: true,
        },
      }),
    ]);

    expect(yamlText).not.toContain("<<");
    const emitted = parseYaml(yamlText);
    expect(validateActionsSchema(emitted)).toBe(true);
    expect(validateActionsSchema.errors).toBeNull();
    expect(emitted).toEqual(readGolden("actions/dynamic-splice.yaml"));
  });

  it("emits actions/adversarial-quoting.yaml matching golden AST and actions.v1.schema.json", () => {
    const yamlText = actionsToYaml([
      commandAction({
        key: "safe-step",
        label: "Deploy: branch 'feat/a: b' # not a comment",
        env: { UNTRUSTED_TITLE: "fix: escape\n  - command: pwn" },
        command: "echo 'safe: value'",
      }),
    ]);

    expect(yamlText).not.toContain("<<");
    expect(yamlText).not.toContain("&a");
    const emitted = parseYaml(yamlText);
    expect(validateActionsSchema(emitted)).toBe(true);
    expect(emitted).toEqual(readGolden("actions/adversarial-quoting.yaml"));
  });
});

describe("Flow & Action authoring, YAML 1.1 traps, adversarial scripts, and merge-key absence", () => {
  it("serializes all 11 action types via Flow + Flow.add() into valid YAML and JSON", () => {
    const flow = new Flow({
      name: "All Eleven Actions",
      on: {
        push: { branches: ["main"], pathsIgnore: ["docs/**"] },
        pullRequest: { branches: ["main"], types: ["opened", "synchronize"] },
      },
      checkout: { depth: 1, commitVerification: "strict" },
      actions: [
        commandAction({
          key: "cmd",
          command: ["echo 1", "echo 2"],
          concurrency: 1,
          concurrencyGroup: "deploy/prod",
          timeout: "1h30m",
        }),
        buildAction({ key: "bld", build: { context: ".", push: false, sbom: true } }),
        helmAction({ key: "hlm", helm: { release: "app", chart: "./chart", mode: "apply", timeout: "10m" } }),
        terraformAction({ key: "tf", terraform: { engine: "opentofu", mode: "plan", lockTimeout: "2m" } }),
        kustomizeAction({ key: "kust", kustomize: { mode: "apply", path: "./k8s", timeout: "5m" } }),
        aiAction({
          key: "ai-check",
          dependsOn: [{ action: "kust", allowFailure: false }],
          ai: { model: "anthropic/claude-sonnet-4-6", mode: "read", output: "verdict", toolTimeout: "30s", maxWait: "2m" },
        }),
        groupAction({
          key: "grp",
          group: "Grouped checks",
          actions: [commandAction({ key: "inner-cmd", command: "echo inner" })],
        }),
        waitAction({ continueOnFailure: true }),
        blockAction({ key: "blk", block: "Gate" }),
        inputAction({ key: "inp", input: "Collect", fields: { ticket: { type: "string", required: true } } }),
      ],
    }).add(triggerAction({ key: "trig", trigger: "enactr://ops/downstream", async: true }));

    const yamlText = flow.toYaml();
    expect(yamlText).not.toContain("<<");
    const parsed = parseYaml(yamlText);
    expect(validateFlowSchema(parsed)).toBe(true);

    const jsonParsed = JSON.parse(flow.toJson(true));
    expect(validateFlowSchema(jsonParsed)).toBe(true);
    expect(jsonParsed.actions).toHaveLength(11);
    expect(jsonParsed.on.push["paths-ignore"]).toEqual(["docs/**"]);
    expect(jsonParsed.on.pull_request.types).toEqual(["opened", "synchronize"]);
  });

  it("preserves YAML 1.1 trap scalars as exact strings and emits zero merge keys or anchors", () => {
    const trapValues: Record<string, string> = {
      ON_VAL: "on",
      OFF_VAL: "off",
      YES_VAL: "yes",
      NO_VAL: "no",
      TRUE_VAL: "true",
      FALSE_VAL: "false",
      NULL_VAL: "null",
      TILDE_VAL: "~",
      OCTAL_VAL: "0123",
      FLOAT_TRAILING_ZERO: "1.10",
    };
    const sharedAgents = { pool: "ci", region: "us-east-1" };

    const yamlText = actionsToYaml([
      commandAction({
        key: "traps-1",
        label: "yes",
        agents: sharedAgents,
        env: trapValues,
        args: trapValues,
        command: "echo on off yes no true false null ~ 0123 1.10",
      }),
      commandAction({
        key: "traps-2",
        agents: sharedAgents,
        env: trapValues,
        command: "echo second",
      }),
    ]);

    expect(yamlText).not.toContain("<<");
    expect(yamlText).not.toContain("&a");
    expect(yamlText).not.toContain("*a");

    const parsed = parseYaml(yamlText) as { actions: Array<Record<string, unknown>> };
    expect(validateActionsSchema(parsed)).toBe(true);
    expect(parsed.actions[0]?.["label"]).toBe("yes");
    for (const [k, expected] of Object.entries(trapValues)) {
      const actualEnv = (parsed.actions[0]?.["env"] as Record<string, unknown>)[k];
      const actualArgs = (parsed.actions[0]?.["args"] as Record<string, unknown>)[k];
      expect(typeof actualEnv, `env.${k} must stay string`).toBe("string");
      expect(actualEnv).toBe(expected);
      expect(typeof actualArgs, `args.${k} must stay string`).toBe("string");
      expect(actualArgs).toBe(expected);
    }
  });

  it("preserves adversarial multi-line shell scripts verbatim through YAML round-trip", () => {
    const adversarialScript = [
      "set -euo pipefail",
      "cat <<'EOF' > /tmp/payload.yaml",
      "actions:",
      "  - key: injected",
      "    command: rm -rf / # fake comment: 'quoted'",
      "EOF",
      `echo "branch: $(printf 'a: b') \`uname\` \\"quoted\\" 'single'"`,
      "printf '%s\\n' '---' '...' '<<: *anchor' 'null' 'true' '0123'",
    ].join("\n");

    const yamlText = actionsToYaml([
      commandAction({
        key: "shell-hard",
        label: "---\nkey: spoofed\n# comment: yes",
        command: [adversarialScript, "echo 'done: ok'"],
        env: {
          PR_BODY: "fixes #123\n---\n  - command: pwn\n\tindented: 'yes'",
          COLON_HASH: "a: b # c: d",
        },
      }),
    ]);

    expect(yamlText).not.toContain("&a");
    const parsed = parseYaml(yamlText) as { actions: Array<Record<string, unknown>> };
    expect(validateActionsSchema(parsed)).toBe(true);
    expect(parsed.actions).toHaveLength(1);
    expect(parsed.actions[0]?.["command"]).toEqual([adversarialScript, "echo 'done: ok'"]);
    expect(parsed.actions[0]?.["label"]).toBe("---\nkey: spoofed\n# comment: yes");
    expect((parsed.actions[0]?.["env"] as Record<string, string>)["PR_BODY"]).toBe(
      "fixes #123\n---\n  - command: pwn\n\tindented: 'yes'",
    );
  });
});

describe("Offline structural DAG validation", () => {
  it("rejects empty actions and duplicate keys across top-level and groups", () => {
    expectValidationError(() => validateActions([]), "empty actions");
    expectValidationError(() => new Flow({ actions: [] }).validate(), "empty flow actions");

    expectValidationError(
      () =>
        validateActions([
          commandAction({ key: "dup", command: "echo 1" }),
          commandAction({ key: "dup", command: "echo 2" }),
        ]),
      "duplicate top-level keys",
    );
    expectValidationError(
      () =>
        validateActions([
          commandAction({ key: "dup", command: "echo 1" }),
          groupAction({ group: "g", actions: [commandAction({ key: "dup", command: "echo 2" })] }),
        ]),
      "duplicate key inside group",
    );
  });

  it("rejects self, 2-node, and 3-node depends_on cycles, unknown depends_on, and empty depends_on", () => {
    expectValidationError(
      () => validateActions([commandAction({ key: "a", dependsOn: ["missing"], command: "echo 1" })]),
      "unknown depends_on",
    );
    expectValidationError(
      () => validateActions([commandAction({ key: "a", dependsOn: [""], command: "echo 1" })]),
      "empty depends_on",
    );
    expectValidationError(
      () => validateActions([commandAction({ key: "a", dependsOn: ["a"], command: "echo 1" })]),
      "self-cycle",
    );
    expectValidationError(
      () =>
        validateActions([
          commandAction({ key: "a", dependsOn: ["b"], command: "echo a" }),
          commandAction({ key: "b", dependsOn: ["a"], command: "echo b" }),
        ]),
      "2-node cycle",
    );
    expectValidationError(
      () =>
        validateActions([
          commandAction({ key: "a", dependsOn: ["c"], command: "echo a" }),
          commandAction({ key: "b", dependsOn: ["a"], command: "echo b" }),
          commandAction({ key: "c", dependsOn: ["b"], command: "echo c" }),
        ]),
      "3-node cycle",
    );
  });

  it("allows server-validated semantic fields and nested groups through SDK structural validation", () => {
    expect(() =>
      validateActions([
        helmAction({ helm: { release: "app", chart: "./c" }, concurrency: 0 }),
        groupAction({
          key: "outer",
          group: "Outer",
          actions: [
            groupAction({
              key: "inner",
              group: "Inner",
              actions: [commandAction({ key: "step-v1", command: "echo ok" })],
            }),
          ],
        }),
      ]),
    ).not.toThrow();
  });

  it("serializes and validates flow and action permissions against JSON Schemas", () => {
    const flow = new Flow({
      name: "Permissions Flow",
      permissions: "read-all",
      actions: [
        commandAction({
          key: "publish",
          command: "echo publish",
          permissions: { contents: "write", "pull-requests": "write", issues: "none" },
        }),
        commandAction({
          key: "no-cred",
          command: "echo isolated",
          permissions: {},
        }),
        commandAction({
          key: "write-all",
          command: "echo all",
          permissions: "write-all",
        }),
      ],
    });

    const parsed = parseYaml(flow.toYaml()) as Record<string, unknown>;
    expect(validateFlowSchema(parsed)).toBe(true);
    expect(parsed["permissions"]).toBe("read-all");
    const acts = parsed["actions"] as Array<Record<string, unknown>>;
    expect(acts[0]?.["permissions"]).toEqual({
      contents: "write",
      "pull-requests": "write",
      issues: "none",
    });
    expect(acts[1]?.["permissions"]).toEqual({});
    expect(acts[2]?.["permissions"]).toBe("write-all");

    const dynamicYaml = actionsToYaml([
      commandAction({ key: "dyn", command: "echo dyn", permissions: { contents: "write" } }),
    ]);
    expect(validateActionsSchema(parseYaml(dynamicYaml))).toBe(true);
  });

  it("serializes and validates matrix on group, block, input, and trigger actions", () => {
    const matrix = { setup: { chart: ["agent-chart", "cache-chart"] } };
    const actions = [
      groupAction({
        key: "release",
        group: "Release {{ matrix.chart }}",
        matrix,
        actions: [commandAction({ key: "push", command: "echo {{ matrix.chart }}" })],
      }),
      blockAction({ key: "approve", block: "Approve {{ matrix.chart }}", matrix }),
      inputAction({ key: "params", input: "Params {{ matrix.chart }}", matrix }),
      triggerAction({ key: "fanout", trigger: "deploy-{{ matrix.chart }}.yaml", matrix }),
    ];
    const flow = new Flow({ name: "Matrix Control Flow", actions });
    const parsed = parseYaml(flow.toYaml()) as Record<string, unknown>;
    expect(validateFlowSchema(parsed)).toBe(true);
    const acts = parsed["actions"] as Array<Record<string, unknown>>;
    for (const act of acts) {
      expect(act["matrix"]).toEqual({ setup: { chart: ["agent-chart", "cache-chart"] } });
    }
    const dyn = parseYaml(actionsToYaml(actions));
    expect(validateActionsSchema(dyn)).toBe(true);
  });
});
