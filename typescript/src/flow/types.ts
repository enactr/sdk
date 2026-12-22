export type StringOrList = string | readonly string[];

export interface TriggerEvent {
  branches?: StringOrList;
  branchesIgnore?: StringOrList;
  tags?: StringOrList;
  tagsIgnore?: StringOrList;
  paths?: StringOrList;
  pathsIgnore?: StringOrList;
  types?: StringOrList;
  workflows?: StringOrList;
}

export interface ScheduleTrigger {
  cron: string;
  timezone?: string;
}

export interface Triggers {
  push?: TriggerEvent;
  pullRequest?: TriggerEvent;
  pullRequestTarget?: TriggerEvent;
  schedule?: readonly ScheduleTrigger[];
  release?: TriggerEvent;
  mergeGroup?: TriggerEvent;
  repositoryDispatch?: TriggerEvent;
  workflowRun?: TriggerEvent;
}

export type InputType = "string" | "boolean" | "number" | "choice";

export interface InputSpec {
  type?: InputType;
  description?: string;
  required?: boolean;
  default?: string | number | boolean;
  options?: readonly string[];
}

export interface ResourceSpec {
  cpu?: string;
  memory?: string;
}

export type StorageScope = "run" | "global";

export interface StorageAuth {
  tokenEnv?: string;
  usernameEnv?: string;
  passwordEnv?: string;
}

export interface S3Backend {
  name: string;
  bucket: string;
  region?: string;
  endpoint?: string;
  path?: string;
  scope?: StorageScope;
  createBucket?: boolean;
}

export interface HttpBackend {
  name: string;
  url: string;
  auth?: StorageAuth;
  scope?: StorageScope;
}

export interface LocalBackend {
  name: string;
  path: string;
  scope?: StorageScope;
}

export interface StorageConfig {
  s3?: readonly S3Backend[];
  http?: readonly HttpBackend[];
  local?: readonly LocalBackend[];
}

export interface StorageRefObject {
  store: string;
  paths?: readonly string[];
  exclude?: readonly string[];
  from?: string;
  to?: string;
}

export type StorageRef = string | StorageRefObject;

export interface MetadataImport {
  flow: string;
  scope?: string;
  keys?: readonly string[];
}

export type NotifyEvent =
  | "started"
  | "succeeded"
  | "failed"
  | "soft_failed"
  | "canceled"
  | "blocked"
  | "recovered"
  | "approval_required";

export interface SlackRuleOptions {
  channel?: string;
  thread?: boolean;
}

export type PagerDutySeverity = "critical" | "error" | "warning" | "info";

export interface PagerDutyRuleOptions {
  severity?: PagerDutySeverity;
  dedupKey?: string;
  component?: string;
  group?: string;
  class?: string;
}

export interface NotifyRule {
  channel: string;
  on?: readonly NotifyEvent[];
  if?: string;
  title?: string;
  message?: string;
  data?: Readonly<Record<string, string>>;
  slack?: SlackRuleOptions;
  pagerduty?: PagerDutyRuleOptions;
}

export interface CheckoutConfig {
  skip?: boolean;
  depth?: number;
  submodules?: boolean | "recursive";
  sparse?: readonly string[];
  commitVerification?: "strict" | "off";
}

export interface DependencyRefObject {
  action: string;
  allowFailure?: boolean;
}

export type DependencyRef = string | DependencyRefObject;

export type SkipValue = boolean | string;

export type ExitStatusMatch = number | "*";

export interface AutoRetry {
  limit?: number;
  exitStatus?: ExitStatusMatch;
}

export interface RetryConfig {
  automatic?: readonly AutoRetry[];
}

export interface SoftFailEntry {
  exitStatus: ExitStatusMatch;
}

export type SoftFail = boolean | readonly SoftFailEntry[];

export interface MatrixAdjustment {
  with: Readonly<Record<string, unknown>>;
  skip?: SkipValue;
  softFail?: SoftFail;
}

export interface MatrixConfig {
  setup: Readonly<Record<string, readonly unknown[]>>;
  adjustments?: readonly MatrixAdjustment[];
}

export type DeployMode = "apply" | "plan" | "destroy";

export type DeployApproval = boolean | { prompt?: string };

export interface RegistryAuth {
  server?: string;
  username?: string;
  password?: string;
}

export interface KubernetesAuth {
  kubeconfigSecret?: string;
  context?: string;
  server?: string;
  caSecret?: string;
  tokenSecret?: string;
  clientCertSecret?: string;
  clientKeySecret?: string;
}

export type PermissionLevel = "read" | "write" | "none";

export type PermissionScope =
  | "actions"
  | "checks"
  | "contents"
  | "deployments"
  | "discussions"
  | "environments"
  | "issues"
  | "metadata"
  | "packages"
  | "pages"
  | "pull-requests"
  | "pull_requests"
  | "security-events"
  | "security_events"
  | "statuses";

export type Permissions =
  | "read-all"
  | "write-all"
  | Readonly<Partial<Record<PermissionScope, PermissionLevel>>>;

export interface CommonActionFields {
  key?: string;
  label?: string;
  if?: string;
  dependsOn?: readonly DependencyRef[];
  branches?: StringOrList;
  skip?: SkipValue;
  allowDependencyFailure?: boolean;
  notify?: readonly NotifyRule[];
}

export interface TaskActionFields extends CommonActionFields {
  env?: Readonly<Record<string, string>>;
  agents?: Readonly<Record<string, string>>;
  resources?: string;
  timeout?: string;
  priority?: number;
  matrix?: MatrixConfig;
  retry?: RetryConfig;
  softFail?: SoftFail;
  concurrency?: number;
  concurrencyGroup?: string;
  secrets?: Readonly<Record<string, string>>;
  variables?: Readonly<Record<string, string>>;
  checkout?: CheckoutConfig;
  permissions?: Permissions;
  pull?: readonly StorageRef[];
}
