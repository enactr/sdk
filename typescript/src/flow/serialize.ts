import { stringify as stringifyYaml } from "yaml";
import type { Action } from "./actions.js";
import type { FlowDefinition } from "./flow.js";
import { serializeAction } from "./serialize-actions.js";
import {
  serializeCheckout,
  serializeInputSpec,
  serializeNotifyRule,
  serializePermissions,
  setIfDefined,
  type PlainObject,
} from "./serialize-common.js";
import type { MetadataImport, StorageConfig, TriggerEvent, Triggers } from "./types.js";
import { validateActions } from "./validate.js";

function cloneRecord<T>(rec: Readonly<Record<string, T>> | undefined): Record<string, T> | undefined {
  return rec ? { ...rec } : undefined;
}

function serializeTriggerEvent(ev: TriggerEvent): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "branches", ev.branches);
  setIfDefined(out, "branches-ignore", ev.branchesIgnore);
  setIfDefined(out, "tags", ev.tags);
  setIfDefined(out, "tags-ignore", ev.tagsIgnore);
  setIfDefined(out, "paths", ev.paths);
  setIfDefined(out, "paths-ignore", ev.pathsIgnore);
  setIfDefined(out, "types", ev.types);
  setIfDefined(out, "workflows", ev.workflows);
  return out;
}

function serializeTriggers(on: Triggers): PlainObject {
  const out: PlainObject = {};
  if (on.push) out["push"] = serializeTriggerEvent(on.push);
  if (on.pullRequest) out["pull_request"] = serializeTriggerEvent(on.pullRequest);
  if (on.pullRequestTarget) out["pull_request_target"] = serializeTriggerEvent(on.pullRequestTarget);
  if (on.schedule) {
    out["schedule"] = on.schedule.map((s) => {
      const item: PlainObject = { cron: s.cron };
      setIfDefined(item, "timezone", s.timezone);
      return item;
    });
  }
  if (on.release) out["release"] = serializeTriggerEvent(on.release);
  if (on.mergeGroup) out["merge_group"] = serializeTriggerEvent(on.mergeGroup);
  if (on.repositoryDispatch) out["repository_dispatch"] = serializeTriggerEvent(on.repositoryDispatch);
  if (on.workflowRun) out["workflow_run"] = serializeTriggerEvent(on.workflowRun);
  return out;
}

function serializeStorage(storage: StorageConfig): PlainObject {
  const out: PlainObject = {};
  if (storage.s3) {
    out["s3"] = storage.s3.map((b) => {
      const item: PlainObject = { name: b.name, bucket: b.bucket };
      setIfDefined(item, "region", b.region);
      setIfDefined(item, "endpoint", b.endpoint);
      setIfDefined(item, "path", b.path);
      setIfDefined(item, "scope", b.scope);
      setIfDefined(item, "create_bucket", b.createBucket);
      return item;
    });
  }
  if (storage.http) {
    out["http"] = storage.http.map((b) => {
      const item: PlainObject = { name: b.name, url: b.url };
      if (b.auth) {
        const auth: PlainObject = {};
        setIfDefined(auth, "token_env", b.auth.tokenEnv);
        setIfDefined(auth, "username_env", b.auth.usernameEnv);
        setIfDefined(auth, "password_env", b.auth.passwordEnv);
        item["auth"] = auth;
      }
      setIfDefined(item, "scope", b.scope);
      return item;
    });
  }
  if (storage.local) {
    out["local"] = storage.local.map((b) => {
      const item: PlainObject = { name: b.name, path: b.path };
      setIfDefined(item, "scope", b.scope);
      return item;
    });
  }
  return out;
}

function serializeMetadataImport(imp: MetadataImport): PlainObject {
  const out: PlainObject = { flow: imp.flow };
  setIfDefined(out, "scope", imp.scope);
  if (imp.keys) out["keys"] = [...imp.keys];
  return out;
}

export function serializeFlowDefinition(def: FlowDefinition): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "name", def.name);
  if (def.on) out["on"] = serializeTriggers(def.on);
  if (def.inputs) {
    const inputs: PlainObject = {};
    for (const [k, spec] of Object.entries(def.inputs)) {
      inputs[k] = serializeInputSpec(spec);
    }
    out["inputs"] = inputs;
  }
  setIfDefined(out, "uses", def.uses);
  setIfDefined(out, "env", cloneRecord(def.env));
  setIfDefined(out, "agents", cloneRecord(def.agents));
  setIfDefined(out, "secrets", cloneRecord(def.secrets));
  setIfDefined(out, "variables", cloneRecord(def.variables));
  if (def.storage) out["storage"] = serializeStorage(def.storage);
  setIfDefined(out, "cache", def.cache);
  if (def.resources) {
    const resources: PlainObject = {};
    for (const [k, spec] of Object.entries(def.resources)) {
      const r: PlainObject = {};
      setIfDefined(r, "cpu", spec.cpu);
      setIfDefined(r, "memory", spec.memory);
      resources[k] = r;
    }
    out["resources"] = resources;
  }
  if (def.metadata) {
    const metadata: PlainObject = {};
    for (const [k, imp] of Object.entries(def.metadata)) {
      metadata[k] = serializeMetadataImport(imp);
    }
    out["metadata"] = metadata;
  }
  setIfDefined(out, "concurrency", def.concurrency);
  if (def.notify && def.notify.length > 0) {
    out["notify"] = def.notify.map(serializeNotifyRule);
  }
  if (def.checkout) out["checkout"] = serializeCheckout(def.checkout);
  if (def.permissions !== undefined) out["permissions"] = serializePermissions(def.permissions);
  out["actions"] = def.actions.map(serializeAction);
  return out;
}

function dumpYaml(doc: PlainObject): string {
  return stringifyYaml(doc, { aliasDuplicateObjects: false, lineWidth: 0 });
}

/** Validates and serializes a dynamic `actions:` slice into canonical Enactr YAML. */
export function actionsToYaml(actions: readonly Action[]): string {
  validateActions(actions);
  return dumpYaml({ actions: actions.map(serializeAction) });
}

export function flowToYaml(def: FlowDefinition): string {
  return dumpYaml(serializeFlowDefinition(def));
}

export function flowToJson(def: FlowDefinition, pretty = false): string {
  return JSON.stringify(serializeFlowDefinition(def), null, pretty ? 2 : undefined);
}
