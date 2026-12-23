import type {
  Action,
  AiConfig,
  BuildConfig,
  BuildkitObjectConfig,
  HelmConfig,
  KustomizeConfig,
  TerraformConfig,
  TriggerRunConfig,
} from "./actions.js";
import {
  applyCommonFields,
  applyTaskFields,
  serializeInputSpec,
  serializeKubernetes,
  serializeMatrix,
  serializeRegistry,
  serializeSoftFail,
  serializeStorageRef,
  setIfDefined,
  type PlainObject,
} from "./serialize-common.js";

function serializeBuildkit(bk: string | BuildkitObjectConfig): unknown {
  if (typeof bk === "string") {
    return bk;
  }
  const out: PlainObject = {};
  setIfDefined(out, "addr", bk.addr);
  if (bk.endpoints) out["endpoints"] = { ...bk.endpoints };
  if (bk.tls) {
    const tls: PlainObject = { ca: bk.tls.ca, cert: bk.tls.cert, key: bk.tls.key };
    setIfDefined(tls, "servername", bk.tls.servername ?? bk.tls.serverName);
    out["tls"] = tls;
  }
  return out;
}

function serializeBuild(cfg: BuildConfig): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "context", cfg.context);
  setIfDefined(out, "dockerfile", cfg.dockerfile);
  setIfDefined(out, "target", cfg.target);
  if (cfg.platforms) out["platforms"] = [...cfg.platforms];
  if (cfg.tags) out["tags"] = [...cfg.tags];
  if (cfg.args) out["args"] = { ...cfg.args };
  if (cfg.secrets) out["secrets"] = [...cfg.secrets];
  if (cfg.registry) out["registry"] = serializeRegistry(cfg.registry);
  setIfDefined(out, "cache", cfg.cache);
  setIfDefined(out, "push", cfg.push);
  setIfDefined(out, "provenance", cfg.provenance);
  setIfDefined(out, "sbom", cfg.sbom);
  if (cfg.buildkit !== undefined) out["buildkit"] = serializeBuildkit(cfg.buildkit);
  return out;
}

function serializeHelm(cfg: HelmConfig): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "mode", cfg.mode);
  setIfDefined(out, "approve", cfg.approve);
  setIfDefined(out, "annotate", cfg.annotate);
  setIfDefined(out, "image", cfg.image);
  out["release"] = cfg.release;
  out["chart"] = cfg.chart;
  setIfDefined(out, "repo", cfg.repo);
  if (cfg.repoAuth) out["repo_auth"] = { username: cfg.repoAuth.username, password: cfg.repoAuth.password };
  if (cfg.registry) out["registry"] = serializeRegistry(cfg.registry);
  setIfDefined(out, "version", cfg.version);
  setIfDefined(out, "namespace", cfg.namespace);
  setIfDefined(out, "create_namespace", cfg.createNamespace);
  if (cfg.values) out["values"] = [...cfg.values];
  if (cfg.set) out["set"] = { ...cfg.set };
  if (cfg.setString) out["set_string"] = { ...cfg.setString };
  setIfDefined(out, "atomic", cfg.atomic);
  setIfDefined(out, "wait", cfg.wait);
  setIfDefined(out, "timeout", cfg.timeout);
  setIfDefined(out, "history_max", cfg.historyMax);
  setIfDefined(out, "dependency_update", cfg.dependencyUpdate);
  setIfDefined(out, "test", cfg.test);
  if (cfg.kubernetes) out["kubernetes"] = serializeKubernetes(cfg.kubernetes);
  return out;
}

function serializeTerraform(cfg: TerraformConfig): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "engine", cfg.engine);
  setIfDefined(out, "mode", cfg.mode);
  setIfDefined(out, "approve", cfg.approve);
  setIfDefined(out, "annotate", cfg.annotate);
  setIfDefined(out, "image", cfg.image);
  setIfDefined(out, "dir", cfg.dir);
  setIfDefined(out, "version", cfg.version);
  setIfDefined(out, "workspace", cfg.workspace);
  if (cfg.varFiles) out["var_files"] = [...cfg.varFiles];
  if (cfg.vars) out["vars"] = { ...cfg.vars };
  if (cfg.backendConfig) out["backend_config"] = { ...cfg.backendConfig };
  setIfDefined(out, "cli_config_secret", cfg.cliConfigSecret);
  if (cfg.targets) out["targets"] = [...cfg.targets];
  setIfDefined(out, "parallelism", cfg.parallelism);
  setIfDefined(out, "refresh", cfg.refresh);
  setIfDefined(out, "lock_timeout", cfg.lockTimeout);
  setIfDefined(out, "save_plan", cfg.savePlan);
  setIfDefined(out, "plan_store", cfg.planStore);
  setIfDefined(out, "plugin_cache", cfg.pluginCache);
  if (cfg.outputs) out["outputs"] = [...cfg.outputs];
  return out;
}

function serializeKustomize(cfg: KustomizeConfig): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "mode", cfg.mode);
  setIfDefined(out, "approve", cfg.approve);
  setIfDefined(out, "annotate", cfg.annotate);
  setIfDefined(out, "image", cfg.image);
  setIfDefined(out, "path", cfg.path);
  setIfDefined(out, "namespace", cfg.namespace);
  if (cfg.images) {
    out["images"] = cfg.images.map((img) => {
      const item: PlainObject = { name: img.name };
      setIfDefined(item, "new_name", img.newName);
      setIfDefined(item, "new_tag", img.newTag);
      setIfDefined(item, "digest", img.digest);
      return item;
    });
  }
  setIfDefined(out, "server_side", cfg.serverSide);
  setIfDefined(out, "force_conflicts", cfg.forceConflicts);
  setIfDefined(out, "field_manager", cfg.fieldManager);
  setIfDefined(out, "prune", cfg.prune);
  setIfDefined(out, "enable_helm", cfg.enableHelm);
  if (cfg.waitFor) out["wait_for"] = [...cfg.waitFor];
  setIfDefined(out, "timeout", cfg.timeout);
  if (cfg.kubernetes) out["kubernetes"] = serializeKubernetes(cfg.kubernetes);
  return out;
}

function serializeAi(cfg: AiConfig): PlainObject {
  const out: PlainObject = { model: cfg.model };
  setIfDefined(out, "provider", cfg.provider);
  setIfDefined(out, "base_url", cfg.baseUrl);
  setIfDefined(out, "api_key", cfg.apiKey);
  setIfDefined(out, "mode", cfg.mode);
  setIfDefined(out, "output", cfg.output);
  setIfDefined(out, "prompt", cfg.prompt);
  setIfDefined(out, "prompt_file", cfg.promptFile);
  if (cfg.context) {
    const ctx: PlainObject = {};
    for (const [k, v] of Object.entries(cfg.context)) {
      ctx[k] = typeof v === "string" ? v : { from_metadata: v.fromMetadata };
    }
    out["context"] = ctx;
  }
  if (cfg.namespaces) out["namespaces"] = [...cfg.namespaces];
  setIfDefined(out, "temperature", cfg.temperature);
  setIfDefined(out, "max_tokens", cfg.maxTokens);
  setIfDefined(out, "max_turns", cfg.maxTurns);
  setIfDefined(out, "reasoning_effort", cfg.reasoningEffort);
  setIfDefined(out, "tool_timeout", cfg.toolTimeout);
  setIfDefined(out, "max_tool_output_bytes", cfg.maxToolOutputBytes);
  setIfDefined(out, "max_wait", cfg.maxWait);
  setIfDefined(out, "annotate", cfg.annotate);
  setIfDefined(out, "image", cfg.image);
  if (cfg.kubernetes) out["kubernetes"] = serializeKubernetes(cfg.kubernetes);
  return out;
}

function serializeTriggerRun(run: TriggerRunConfig): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "branch", run.branch);
  setIfDefined(out, "commit", run.commit);
  setIfDefined(out, "message", run.message);
  if (run.env) out["env"] = { ...run.env };
  if (run.metaData) out["meta_data"] = { ...run.metaData };
  return out;
}

export function serializeAction(action: Action): PlainObject {
  const out: PlainObject = {};
  switch (action.kind) {
    case "command":
      applyTaskFields(out, action);
      setIfDefined(out, "uses", action.uses);
      setIfDefined(out, "remote", action.remote);
      setIfDefined(out, "parallelism", action.parallelism);
      if (action.args) out["args"] = { ...action.args };
      if (action.push) out["push"] = action.push.map(serializeStorageRef);
      out["command"] = Array.isArray(action.command) ? [...action.command] : action.command;
      break;
    case "build":
      applyTaskFields(out, action);
      out["build"] = serializeBuild(action.build);
      break;
    case "helm":
      applyTaskFields(out, action);
      out["helm"] = serializeHelm(action.helm);
      break;
    case "terraform":
      applyTaskFields(out, action);
      out["terraform"] = serializeTerraform(action.terraform);
      break;
    case "kustomize":
      applyTaskFields(out, action);
      out["kustomize"] = serializeKustomize(action.kustomize);
      break;
    case "ai":
      applyTaskFields(out, action);
      out["ai"] = serializeAi(action.ai);
      break;
    case "group":
      applyCommonFields(out, action);
      out["group"] = action.group;
      if (action.agents) out["agents"] = { ...action.agents };
      if (action.matrix) out["matrix"] = serializeMatrix(action.matrix);
      out["actions"] = action.actions.map(serializeAction);
      break;
    case "wait":
      applyCommonFields(out, action);
      out["wait"] = action.wait ?? null;
      setIfDefined(out, "continue_on_failure", action.continueOnFailure);
      break;
    case "block":
      applyCommonFields(out, action);
      out["block"] = action.block;
      setIfDefined(out, "prompt", action.prompt);
      if (action.matrix) out["matrix"] = serializeMatrix(action.matrix);
      break;
    case "input":
      applyCommonFields(out, action);
      out["input"] = action.input;
      setIfDefined(out, "prompt", action.prompt);
      if (action.fields) {
        const fields: PlainObject = {};
        for (const [k, spec] of Object.entries(action.fields)) {
          fields[k] = serializeInputSpec(spec);
        }
        out["fields"] = fields;
      }
      if (action.matrix) out["matrix"] = serializeMatrix(action.matrix);
      break;
    case "trigger":
      applyCommonFields(out, action);
      out["trigger"] = action.trigger;
      setIfDefined(out, "async", action.async);
      if (action.run) out["run"] = serializeTriggerRun(action.run);
      if (action.softFail !== undefined) out["soft_fail"] = serializeSoftFail(action.softFail);
      if (action.matrix) out["matrix"] = serializeMatrix(action.matrix);
      break;
  }
  return out;
}
