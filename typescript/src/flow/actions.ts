import type {
  CommonActionFields,
  DeployApproval,
  DeployMode,
  InputSpec,
  KubernetesAuth,
  MatrixConfig,
  RegistryAuth,
  SoftFail,
  StorageRef,
  StringOrList,
  TaskActionFields,
} from "./types.js";

export interface CommandActionConfig extends TaskActionFields {
  command: StringOrList;
  uses?: string;
  remote?: string;
  parallelism?: number;
  args?: Readonly<Record<string, string>>;
  push?: readonly StorageRef[];
}

export interface CommandAction extends CommandActionConfig {
  readonly kind: "command";
}

export interface BuildkitTlsConfig {
  ca: string;
  cert: string;
  key: string;
  servername?: string;
  serverName?: string;
}

export interface BuildkitObjectConfig {
  addr?: string;
  endpoints?: Readonly<Record<string, string>>;
  tls?: BuildkitTlsConfig;
}

export interface BuildConfig {
  context?: string;
  dockerfile?: string;
  target?: string;
  platforms?: readonly string[];
  tags?: readonly string[];
  args?: Readonly<Record<string, string>>;
  secrets?: readonly string[];
  registry?: RegistryAuth;
  cache?: "registry" | "local" | "none";
  push?: boolean;
  provenance?: "none" | "min" | "max";
  sbom?: boolean;
  buildkit?: string | BuildkitObjectConfig;
}

export interface BuildActionConfig extends TaskActionFields {
  build: BuildConfig;
}

export interface BuildAction extends BuildActionConfig {
  readonly kind: "build";
}

export interface HelmRepoAuth {
  username: string;
  password: string;
}

export interface HelmConfig {
  mode?: DeployMode;
  approve?: DeployApproval;
  annotate?: boolean;
  image?: string;
  release: string;
  chart: string;
  repo?: string;
  repoAuth?: HelmRepoAuth;
  registry?: RegistryAuth;
  version?: string;
  namespace?: string;
  createNamespace?: boolean;
  values?: readonly string[];
  set?: Readonly<Record<string, string>>;
  setString?: Readonly<Record<string, string>>;
  atomic?: boolean;
  wait?: boolean;
  timeout?: string;
  historyMax?: number;
  dependencyUpdate?: boolean;
  test?: boolean;
  kubernetes?: KubernetesAuth;
}

export interface HelmActionConfig extends TaskActionFields {
  helm: HelmConfig;
}

export interface HelmAction extends HelmActionConfig {
  readonly kind: "helm";
}

export interface TerraformConfig {
  engine?: "terraform" | "opentofu";
  mode?: DeployMode;
  approve?: DeployApproval;
  annotate?: boolean;
  image?: string;
  dir?: string;
  version?: string;
  workspace?: string;
  varFiles?: readonly string[];
  vars?: Readonly<Record<string, string>>;
  backendConfig?: Readonly<Record<string, string>>;
  cliConfigSecret?: string;
  targets?: readonly string[];
  parallelism?: number;
  refresh?: boolean;
  lockTimeout?: string;
  savePlan?: boolean;
  planStore?: string;
  pluginCache?: boolean;
  outputs?: readonly string[];
}

export interface TerraformActionConfig extends TaskActionFields {
  terraform: TerraformConfig;
}

export interface TerraformAction extends TerraformActionConfig {
  readonly kind: "terraform";
}

export interface KustomizeImageOverride {
  name: string;
  newName?: string;
  newTag?: string;
  digest?: string;
}

export interface KustomizeConfig {
  mode?: DeployMode;
  approve?: DeployApproval;
  annotate?: boolean;
  image?: string;
  path?: string;
  namespace?: string;
  images?: readonly KustomizeImageOverride[];
  serverSide?: boolean;
  forceConflicts?: boolean;
  fieldManager?: string;
  prune?: string;
  enableHelm?: boolean;
  waitFor?: readonly string[];
  timeout?: string;
  kubernetes?: KubernetesAuth;
}

export interface KustomizeActionConfig extends TaskActionFields {
  kustomize: KustomizeConfig;
}

export interface KustomizeAction extends KustomizeActionConfig {
  readonly kind: "kustomize";
}

export type AiContextValue = string | { readonly fromMetadata: string };

export interface AiConfig {
  model: string;
  provider?: string;
  baseUrl?: string;
  apiKey?: string;
  mode?: "read" | "mutate";
  output?: "text" | "verdict";
  prompt?: string;
  promptFile?: string;
  context?: Readonly<Record<string, AiContextValue>>;
  namespaces?: readonly string[];
  temperature?: number;
  maxTokens?: number;
  maxTurns?: number;
  reasoningEffort?: string;
  toolTimeout?: string;
  maxToolOutputBytes?: number;
  maxWait?: string;
  annotate?: boolean;
  image?: string;
  kubernetes?: KubernetesAuth;
}

export interface AiActionConfig extends TaskActionFields {
  ai: AiConfig;
}

export interface AiAction extends AiActionConfig {
  readonly kind: "ai";
}

export interface GroupActionConfig extends CommonActionFields {
  group: string;
  actions: readonly Action[];
  agents?: Readonly<Record<string, string>>;
  matrix?: MatrixConfig;
}

export interface GroupAction extends GroupActionConfig {
  readonly kind: "group";
}

export interface WaitActionConfig extends CommonActionFields {
  wait?: string | null;
  continueOnFailure?: boolean;
}

export interface WaitAction extends WaitActionConfig {
  readonly kind: "wait";
}

export interface BlockActionConfig extends CommonActionFields {
  block: string;
  prompt?: string;
  matrix?: MatrixConfig;
}

export interface BlockAction extends BlockActionConfig {
  readonly kind: "block";
}

export interface InputActionConfig extends CommonActionFields {
  input: string;
  prompt?: string;
  fields?: Readonly<Record<string, InputSpec>>;
  matrix?: MatrixConfig;
}

export interface InputAction extends InputActionConfig {
  readonly kind: "input";
}

export interface TriggerRunConfig {
  branch?: string;
  commit?: string;
  message?: string;
  env?: Readonly<Record<string, string>>;
  metaData?: Readonly<Record<string, string>>;
}

export interface TriggerActionConfig extends CommonActionFields {
  trigger: string;
  async?: boolean;
  run?: TriggerRunConfig;
  softFail?: SoftFail;
  matrix?: MatrixConfig;
}

export interface TriggerAction extends TriggerActionConfig {
  readonly kind: "trigger";
}

export type Action =
  | CommandAction
  | BuildAction
  | HelmAction
  | TerraformAction
  | KustomizeAction
  | AiAction
  | GroupAction
  | WaitAction
  | BlockAction
  | InputAction
  | TriggerAction;

export function commandAction(cfg: CommandActionConfig): CommandAction {
  return { ...cfg, kind: "command" };
}

export function buildAction(cfg: BuildActionConfig): BuildAction {
  return { ...cfg, kind: "build" };
}

export function helmAction(cfg: HelmActionConfig): HelmAction {
  return { ...cfg, kind: "helm" };
}

export function terraformAction(cfg: TerraformActionConfig): TerraformAction {
  return { ...cfg, kind: "terraform" };
}

export function kustomizeAction(cfg: KustomizeActionConfig): KustomizeAction {
  return { ...cfg, kind: "kustomize" };
}

export function aiAction(cfg: AiActionConfig): AiAction {
  return { ...cfg, kind: "ai" };
}

export function groupAction(cfg: GroupActionConfig): GroupAction {
  return { ...cfg, kind: "group" };
}

export function waitAction(cfg?: WaitActionConfig): WaitAction {
  return { ...(cfg ?? {}), wait: cfg?.wait ?? null, kind: "wait" };
}

export function blockAction(cfg: BlockActionConfig): BlockAction {
  return { ...cfg, kind: "block" };
}

export function inputAction(cfg: InputActionConfig): InputAction {
  return { ...cfg, kind: "input" };
}

export function triggerAction(cfg: TriggerActionConfig): TriggerAction {
  return { ...cfg, kind: "trigger" };
}
