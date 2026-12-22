import { EnactrError } from "../error-base.js";
import type { Action } from "./actions.js";
import type { FlowDefinition } from "./flow.js";

function fail(message: string): never {
  throw new EnactrError("flow_validation", message);
}

interface ActionEntry {
  readonly action: Action;
  readonly path: string;
}

function collectActions(actions: readonly Action[], prefix: string, out: ActionEntry[]): void {
  for (let i = 0; i < actions.length; i++) {
    const action = actions[i]!;
    const path = `${prefix}[${i}]`;
    out.push({ action, path });
    if (action.kind === "group") {
      collectActions(action.actions, `${path}.actions`, out);
    }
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
 * Validates structural DAG invariants on a slice of actions offline in O(V + E):
 * non-empty actions, unique keys, and valid, acyclic depends_on targets.
 * Semantic field validation, limits, and installation checks are enforced server-side.
 */
export function validateActions(actions: readonly Action[]): void {
  if (actions.length === 0) {
    fail("actions must contain at least one action");
  }

  const flattened: ActionEntry[] = [];
  collectActions(actions, "actions", flattened);

  const keys = new Set<string>();
  for (const { action, path } of flattened) {
    if (action.key !== undefined && action.key !== "") {
      if (keys.has(action.key)) {
        fail(`${path}: duplicate action key "${action.key}"`);
      }
      keys.add(action.key);
    }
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

/** Validates structural DAG invariants of a FlowDefinition offline. */
export function validateFlowDefinition(def: FlowDefinition): void {
  validateActions(def.actions);
}
