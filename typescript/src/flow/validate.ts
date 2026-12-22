import { EnactrError } from "../error-base.js";
import type { Action } from "./actions.js";
import type { DeployApproval, NotifyRule, Permissions, StorageConfig, TaskActionFields } from "./types.js";
import type { FlowDefinition } from "./flow.js";

const MAX_ACTIONS = 500;
const MAX_INPUTS = 25;
const MAX_NOTIFY_RULES = 10;
const MAX_NOTIFY_TITLE_BYTES = 256;
const MAX_NOTIFY_MESSAGE_BYTES = 4096;
const MAX_NOTIFY_DATA_KEYS = 32;
const MAX_METADATA_IMPORTS = 64;
const CHANNEL_PATTERN = /^[a-z0-9][a-z0-9_-]{0,62}$/;
const ACTION_KEY_PATTERN = /^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$/;
const DURATION_PATTERN = /^([0-9]+[hms])+$/;
const DEPLOY_MODES = new Set(["apply", "plan", "destroy"]);
const TERRAFORM_ENGINES = new Set(["terraform", "opentofu"]);
const AI_MODES = new Set(["read", "mutate"]);
const PERMISSION_LEVELS = new Set(["read", "write", "none"]);
const PERMISSION_SCOPES: Readonly<Record<string, string>> = {
  actions: "actions",
  checks: "checks",
  contents: "contents",
  deployments: "deployments",
  discussions: "discussions",
  environments: "environments",
  issues: "issues",
  metadata: "metadata",
  packages: "packages",
  pages: "pages",
  "pull-requests": "pull_requests",
  pull_requests: "pull_requests",
  "security-events": "security_events",
  security_events: "security_events",
  statuses: "statuses",
};
const UTF8_ENCODER = new TextEncoder();

function validatePermissions(perms: Permissions | undefined, scope: string): void {
  if (perms === undefined) {
    return;
  }
  if (typeof perms === "string") {
    if (perms !== "read-all" && perms !== "write-all") {
      fail(`${scope}.permissions: invalid shorthand "${perms}" (expected "read-all" or "write-all")`);
    }
    return;
  }
  if (typeof perms !== "object" || perms === null || Array.isArray(perms)) {
    fail(`${scope}.permissions: expected "read-all", "write-all", or a scope mapping`);
  }
  const seen = new Set<string>();
  for (const [key, level] of Object.entries(perms)) {
    if (key === "id-token" || key === "id_token") {
      fail(`${scope}.permissions: "id-token" is not a supported GitHub App installation permission`);
    }
    const canonical = PERMISSION_SCOPES[key];
    if (!canonical) {
      fail(`${scope}.permissions: unknown permission scope "${key}"`);
    }
    if (seen.has(canonical)) {
      fail(`${scope}.permissions: duplicate permission scope "${canonical}"`);
    }
    seen.add(canonical);
    if (typeof level !== "string" || !PERMISSION_LEVELS.has(level)) {
      fail(`${scope}.permissions.${key}: invalid level "${String(level)}" (expected "read", "write", or "none")`);
    }
  }
}

function fail(message: string): never {
  throw new EnactrError("flow_validation", message);
}

function validateDuration(value: string | undefined, label: string): void {
  if (value !== undefined && !DURATION_PATTERN.test(value)) {
    fail(`${label}: invalid duration "${value}" (expected whole h/m/s units like 90s, 15m, 1h30m)`);
  }
}

function validatePositiveInt(value: number | undefined, label: string, min = 1): void {
  if (value !== undefined && (!Number.isInteger(value) || value < min)) {
    fail(`${label} must be an integer >= ${min}`);
  }
}

function validateTaskFields(fields: TaskActionFields, path: string): void {
  validateDuration(fields.timeout, `${path}.timeout`);
  if (fields.concurrency !== undefined) {
    validatePositiveInt(fields.concurrency, `${path}: concurrency`);
    if (!fields.concurrencyGroup?.trim()) {
      fail(`${path}: concurrency > 0 requires a non-empty concurrency_group`);
    }
  }
  validatePermissions(fields.permissions, path);
}

function utf8Length(value: string): number {
  return UTF8_ENCODER.encode(value).byteLength;
}

function isApproveEnabled(approve: DeployApproval | undefined): boolean {
  if (approve === true) {
    return true;
  }
  return typeof approve === "object" && approve !== null;
}

function validateNotifyRules(rules: readonly NotifyRule[] | undefined, scope: string): void {
  if (!rules) {
    return;
  }
  if (rules.length > MAX_NOTIFY_RULES) {
    fail(`${scope}: notify has ${rules.length} rules, maximum is ${MAX_NOTIFY_RULES}`);
  }
  for (let i = 0; i < rules.length; i++) {
    const rule = rules[i]!;
    if (!CHANNEL_PATTERN.test(rule.channel)) {
      fail(`${scope}: notify[${i}].channel "${rule.channel}" is invalid`);
    }
    if (rule.title !== undefined && utf8Length(rule.title) > MAX_NOTIFY_TITLE_BYTES) {
      fail(`${scope}: notify[${i}].title exceeds ${MAX_NOTIFY_TITLE_BYTES} UTF-8 bytes`);
    }
    if (rule.message !== undefined && utf8Length(rule.message) > MAX_NOTIFY_MESSAGE_BYTES) {
      fail(`${scope}: notify[${i}].message exceeds ${MAX_NOTIFY_MESSAGE_BYTES} UTF-8 bytes`);
    }
    if (rule.data && Object.keys(rule.data).length > MAX_NOTIFY_DATA_KEYS) {
      fail(`${scope}: notify[${i}].data exceeds ${MAX_NOTIFY_DATA_KEYS} entries`);
    }
  }
}

function validateStorage(storage: StorageConfig | undefined): void {
  if (!storage) {
    return;
  }
  const seen = new Set<string>();
  const register = (kind: string, name: string) => {
    if (!name.trim()) {
      fail(`storage.${kind}: backend name must not be empty`);
    }
    if (seen.has(name)) {
      fail(`storage: duplicate backend name "${name}"`);
    }
    seen.add(name);
  };
  for (const s3 of storage.s3 ?? []) {
    register("s3", s3.name);
    if (!s3.bucket.trim()) {
      fail(`storage.s3 "${s3.name}": bucket must not be empty`);
    }
  }
  for (const http of storage.http ?? []) {
    register("http", http.name);
    if (!http.url.trim()) {
      fail(`storage.http "${http.name}": url must not be empty`);
    }
  }
  for (const local of storage.local ?? []) {
    register("local", local.name);
    if (!local.path.trim()) {
      fail(`storage.local "${local.name}": path must not be empty`);
    }
  }
}

interface ActionEntry {
  readonly action: Action;
  readonly path: string;
}

function collectActions(
  actions: readonly Action[],
  prefix: string,
  out: ActionEntry[],
  inGroup = false,
): void {
  for (let i = 0; i < actions.length; i++) {
    const action = actions[i]!;
    const path = `${prefix}[${i}]`;
    out.push({ action, path });
    if (action.kind === "group") {
      if (inGroup) {
        fail(`${path}: nested group actions are not allowed`);
      }
      if (!action.group.trim()) {
        fail(`${path}: group label must not be empty`);
      }
      if (action.actions.length === 0) {
        fail(`${path}: group action must contain at least one child action`);
      }
      collectActions(action.actions, `${path}.actions`, out, true);
    }
  }
}

function validateSingleAction(action: Action, path: string): void {
  validateNotifyRules(action.notify, path);

  switch (action.kind) {
    case "command":
      validateTaskFields(action, path);
      if (action.uses && action.remote) {
        fail(`${path}: "uses" and "remote" are mutually exclusive on command actions`);
      }
      if (typeof action.command === "string" && !action.command.trim()) {
        fail(`${path}: command must not be empty`);
      }
      if (Array.isArray(action.command) && (action.command.length === 0 || action.command.some((c) => !c.trim()))) {
        fail(`${path}: command list must not be empty or contain blank commands`);
      }
      validatePositiveInt(action.parallelism, `${path}: command parallelism`);
      break;
    case "build":
      validateTaskFields(action, path);
      break;
    case "helm":
      validateTaskFields(action, path);
      if (!action.helm.release.trim() || !action.helm.chart.trim()) {
        fail(`${path}: helm release and chart must not be empty`);
      }
      if (action.helm.mode !== undefined && !DEPLOY_MODES.has(action.helm.mode)) {
        fail(`${path}: invalid helm mode "${String(action.helm.mode)}"`);
      }
      if (action.helm.mode === "plan" && isApproveEnabled(action.helm.approve)) {
        fail(`${path}: helm mode "plan" cannot be combined with approve`);
      }
      validateDuration(action.helm.timeout, `${path}.helm.timeout`);
      validatePositiveInt(action.helm.historyMax, `${path}: helm.historyMax`, 0);
      break;
    case "terraform":
      validateTaskFields(action, path);
      if (action.terraform.engine !== undefined && !TERRAFORM_ENGINES.has(action.terraform.engine)) {
        fail(`${path}: invalid terraform engine "${String(action.terraform.engine)}"`);
      }
      if (action.terraform.mode !== undefined && !DEPLOY_MODES.has(action.terraform.mode)) {
        fail(`${path}: invalid terraform mode "${String(action.terraform.mode)}"`);
      }
      if (action.terraform.mode === "plan" && isApproveEnabled(action.terraform.approve)) {
        fail(`${path}: terraform mode "plan" cannot be combined with approve`);
      }
      validateDuration(action.terraform.lockTimeout, `${path}.terraform.lock_timeout`);
      validatePositiveInt(action.terraform.parallelism, `${path}: terraform.parallelism`);
      break;
    case "kustomize":
      validateTaskFields(action, path);
      if (action.kustomize.mode !== undefined && !DEPLOY_MODES.has(action.kustomize.mode)) {
        fail(`${path}: invalid kustomize mode "${String(action.kustomize.mode)}"`);
      }
      if (action.kustomize.mode === "plan" && isApproveEnabled(action.kustomize.approve)) {
        fail(`${path}: kustomize mode "plan" cannot be combined with approve`);
      }
      validateDuration(action.kustomize.timeout, `${path}.kustomize.timeout`);
      break;
    case "ai":
      validateTaskFields(action, path);
      if (!action.ai.model.trim()) {
        fail(`${path}: ai.model must not be empty`);
      }
      if (action.ai.mode !== undefined && !AI_MODES.has(action.ai.mode)) {
        fail(`${path}: invalid ai mode "${String(action.ai.mode)}"`);
      }
      validateDuration(action.ai.toolTimeout, `${path}.ai.tool_timeout`);
      validateDuration(action.ai.maxWait, `${path}.ai.max_wait`);
      validatePositiveInt(action.ai.maxTokens, `${path}: ai.max_tokens`);
      validatePositiveInt(action.ai.maxTurns, `${path}: ai.max_turns`);
      validatePositiveInt(action.ai.maxToolOutputBytes, `${path}: ai.max_tool_output_bytes`);
      break;
    case "block":
      if (!action.block.trim()) {
        fail(`${path}: block label must not be empty`);
      }
      break;
    case "input":
      if (!action.input.trim()) {
        fail(`${path}: input label must not be empty`);
      }
      if (action.fields && Object.keys(action.fields).length > MAX_INPUTS) {
        fail(`${path}: input action has more than ${MAX_INPUTS} fields`);
      }
      break;
    case "trigger":
      if (!action.trigger.trim()) {
        fail(`${path}: trigger flow reference must not be empty`);
      }
      break;
    case "group":
    case "wait":
      break;
  }
}

function detectCycles(adjacency: ReadonlyMap<string, readonly string[]>): void {
  // 0 = unvisited, 1 = visiting, 2 = visited
  const state = new Map<string, number>();

  const dfs = (node: string, stack: string[]) => {
    state.set(node, 1);
    stack.push(node);
    for (const dep of adjacency.get(node) ?? []) {
      const depState = state.get(dep) ?? 0;
      if (depState === 1) {
        const cycleStart = stack.indexOf(dep);
        const cyclePath = [...stack.slice(cycleStart), dep].join(" -> ");
        fail(`cyclic depends_on detected: ${cyclePath}`);
      }
      if (depState === 0) {
        dfs(dep, stack);
      }
    }
    stack.pop();
    state.set(node, 2);
  };

  for (const key of adjacency.keys()) {
    if ((state.get(key) ?? 0) === 0) {
      dfs(key, []);
    }
  }
}

/**
 * Validates a slice of actions offline in O(V + E):
 * non-empty, <= 500 flattened cap, unique keys, valid & acyclic depends_on,
 * command uses/remote exclusivity, deploy plan+approve guard, notify bounds.
 */
export function validateActions(actions: readonly Action[]): void {
  if (actions.length === 0) {
    fail("actions must contain at least one action");
  }

  const flattened: ActionEntry[] = [];
  collectActions(actions, "actions", flattened);

  if (flattened.length > MAX_ACTIONS) {
    fail(`flow contains ${flattened.length} actions, exceeding maximum of ${MAX_ACTIONS}`);
  }

  const keys = new Set<string>();
  for (const { action, path } of flattened) {
    if (action.key !== undefined) {
      if (!ACTION_KEY_PATTERN.test(action.key)) {
        fail(`${path}: invalid action key "${action.key}" (must match ^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$)`);
      }
      if (keys.has(action.key)) {
        fail(`${path}: duplicate action key "${action.key}"`);
      }
      keys.add(action.key);
    }
    validateSingleAction(action, path);
  }

  const adjacency = new Map<string, string[]>();
  for (const { action, path } of flattened) {
    if (!action.dependsOn || action.dependsOn.length === 0) {
      continue;
    }
    const deps: string[] = [];
    for (const ref of action.dependsOn) {
      const target = typeof ref === "string" ? ref : ref.action;
      if (!target || !target.trim()) {
        fail(`${path}: dependsOn contains an empty action key`);
      }
      if (!keys.has(target)) {
        fail(`${path}: dependsOn references unknown action key "${target}"`);
      }
      if (action.key && target === action.key) {
        fail(`${path}: action "${action.key}" cannot depend on itself`);
      }
      deps.push(target);
    }
    if (action.key) {
      adjacency.set(action.key, deps);
    }
  }

  detectCycles(adjacency);
}

/** Validates a complete FlowDefinition offline. */
export function validateFlowDefinition(def: FlowDefinition): void {
  if (def.inputs && Object.keys(def.inputs).length > MAX_INPUTS) {
    fail(`flow inputs has ${Object.keys(def.inputs).length} entries, maximum is ${MAX_INPUTS}`);
  }
  if (def.metadata && Object.keys(def.metadata).length > MAX_METADATA_IMPORTS) {
    fail(`flow metadata has ${Object.keys(def.metadata).length} imports, maximum is ${MAX_METADATA_IMPORTS}`);
  }
  if (def.concurrency !== undefined && (!Number.isInteger(def.concurrency) || def.concurrency < 1)) {
    fail("flow concurrency must be an integer >= 1");
  }
  validateNotifyRules(def.notify, "flow");
  validatePermissions(def.permissions, "flow");
  validateStorage(def.storage);
  validateActions(def.actions);
}
