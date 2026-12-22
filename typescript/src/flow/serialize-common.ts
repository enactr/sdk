import type {
  CheckoutConfig,
  CommonActionFields,
  DependencyRef,
  InputSpec,
  KubernetesAuth,
  MatrixConfig,
  NotifyRule,
  Permissions,
  RegistryAuth,
  RetryConfig,
  SoftFail,
  StorageRef,
  TaskActionFields,
} from "./types.js";

export type PlainObject = Record<string, unknown>;

export function setIfDefined(out: PlainObject, key: string, value: unknown): void {
  if (value !== undefined) {
    out[key] = value;
  }
}

export function serializeInputSpec(spec: InputSpec): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "type", spec.type);
  setIfDefined(out, "description", spec.description);
  setIfDefined(out, "required", spec.required);
  setIfDefined(out, "default", spec.default);
  if (spec.options) out["options"] = [...spec.options];
  return out;
}

export function serializeStorageRef(ref: StorageRef): unknown {
  if (typeof ref === "string") {
    return ref;
  }
  const out: PlainObject = { store: ref.store };
  if (ref.paths) out["paths"] = [...ref.paths];
  if (ref.exclude) out["exclude"] = [...ref.exclude];
  setIfDefined(out, "from", ref.from);
  setIfDefined(out, "to", ref.to);
  return out;
}

export function serializeNotifyRule(rule: NotifyRule): PlainObject {
  const out: PlainObject = { channel: rule.channel };
  if (rule.on) out["on"] = [...rule.on];
  setIfDefined(out, "if", rule.if);
  setIfDefined(out, "title", rule.title);
  setIfDefined(out, "message", rule.message);
  if (rule.data) out["data"] = { ...rule.data };
  if (rule.slack) {
    const slack: PlainObject = {};
    setIfDefined(slack, "channel", rule.slack.channel);
    setIfDefined(slack, "thread", rule.slack.thread);
    out["slack"] = slack;
  }
  if (rule.pagerduty) {
    const pd: PlainObject = {};
    setIfDefined(pd, "severity", rule.pagerduty.severity);
    setIfDefined(pd, "dedup_key", rule.pagerduty.dedupKey);
    setIfDefined(pd, "component", rule.pagerduty.component);
    setIfDefined(pd, "group", rule.pagerduty.group);
    setIfDefined(pd, "class", rule.pagerduty.class);
    out["pagerduty"] = pd;
  }
  return out;
}

export function serializeCheckout(cfg: CheckoutConfig): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "skip", cfg.skip);
  setIfDefined(out, "depth", cfg.depth);
  setIfDefined(out, "submodules", cfg.submodules);
  if (cfg.sparse) out["sparse"] = [...cfg.sparse];
  setIfDefined(out, "commit_verification", cfg.commitVerification);
  return out;
}

export function serializePermissions(perms: Permissions): unknown {
  if (typeof perms === "string") {
    return perms;
  }
  return { ...perms };
}

export function serializeDependencyRef(dep: DependencyRef): unknown {
  if (typeof dep === "string") {
    return dep;
  }
  const out: PlainObject = { action: dep.action };
  setIfDefined(out, "allow_failure", dep.allowFailure);
  return out;
}

export function serializeSoftFail(sf: SoftFail): unknown {
  if (typeof sf === "boolean") {
    return sf;
  }
  return sf.map((entry) => ({ exit_status: entry.exitStatus }));
}

export function serializeRetry(retry: RetryConfig): PlainObject {
  const out: PlainObject = {};
  if (retry.automatic) {
    out["automatic"] = retry.automatic.map((entry) => {
      const item: PlainObject = {};
      setIfDefined(item, "limit", entry.limit);
      setIfDefined(item, "exit_status", entry.exitStatus);
      return item;
    });
  }
  return out;
}

export function serializeMatrix(matrix: MatrixConfig): PlainObject {
  const setup: PlainObject = {};
  for (const [k, v] of Object.entries(matrix.setup)) {
    setup[k] = [...v];
  }
  const out: PlainObject = { setup };
  if (matrix.adjustments) {
    out["adjustments"] = matrix.adjustments.map((adj) => {
      const item: PlainObject = { with: { ...adj.with } };
      setIfDefined(item, "skip", adj.skip);
      if (adj.softFail !== undefined) item["soft_fail"] = serializeSoftFail(adj.softFail);
      return item;
    });
  }
  return out;
}

export function serializeRegistry(reg: RegistryAuth): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "server", reg.server);
  setIfDefined(out, "username", reg.username);
  setIfDefined(out, "password", reg.password);
  return out;
}

export function serializeKubernetes(k8s: KubernetesAuth): PlainObject {
  const out: PlainObject = {};
  setIfDefined(out, "kubeconfig_secret", k8s.kubeconfigSecret);
  setIfDefined(out, "context", k8s.context);
  setIfDefined(out, "server", k8s.server);
  setIfDefined(out, "ca_secret", k8s.caSecret);
  setIfDefined(out, "token_secret", k8s.tokenSecret);
  setIfDefined(out, "client_cert_secret", k8s.clientCertSecret);
  setIfDefined(out, "client_key_secret", k8s.clientKeySecret);
  return out;
}

export function applyCommonFields(out: PlainObject, fields: CommonActionFields): void {
  setIfDefined(out, "key", fields.key);
  setIfDefined(out, "label", fields.label);
  setIfDefined(out, "if", fields.if);
  if (fields.dependsOn && fields.dependsOn.length > 0) {
    out["depends_on"] = fields.dependsOn.map(serializeDependencyRef);
  }
  setIfDefined(out, "branches", fields.branches);
  setIfDefined(out, "skip", fields.skip);
  setIfDefined(out, "allow_dependency_failure", fields.allowDependencyFailure);
  if (fields.notify && fields.notify.length > 0) {
    out["notify"] = fields.notify.map(serializeNotifyRule);
  }
}

export function applyTaskFields(out: PlainObject, fields: TaskActionFields): void {
  applyCommonFields(out, fields);
  if (fields.env) out["env"] = { ...fields.env };
  if (fields.agents) out["agents"] = { ...fields.agents };
  setIfDefined(out, "resources", fields.resources);
  setIfDefined(out, "timeout", fields.timeout);
  setIfDefined(out, "priority", fields.priority);
  if (fields.matrix) out["matrix"] = serializeMatrix(fields.matrix);
  if (fields.retry) out["retry"] = serializeRetry(fields.retry);
  if (fields.softFail !== undefined) out["soft_fail"] = serializeSoftFail(fields.softFail);
  setIfDefined(out, "concurrency", fields.concurrency);
  setIfDefined(out, "concurrency_group", fields.concurrencyGroup);
  if (fields.secrets) out["secrets"] = { ...fields.secrets };
  if (fields.variables) out["variables"] = { ...fields.variables };
  if (fields.checkout) out["checkout"] = serializeCheckout(fields.checkout);
  if (fields.permissions !== undefined) out["permissions"] = serializePermissions(fields.permissions);
  if (fields.pull) out["pull"] = fields.pull.map(serializeStorageRef);
}
