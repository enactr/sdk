package flow

import (
	"fmt"
	"time"
)

// TerraformEngine selects Terraform or OpenTofu.
type TerraformEngine string

const (
	EngineTerraform TerraformEngine = "terraform"
	EngineOpenTofu  TerraformEngine = "opentofu"
)

// TerraformSpec configures a `terraform:` action.
type TerraformSpec struct {
	Engine          TerraformEngine
	Mode            DeployMode
	Approve         DeployApproval
	Annotate        *bool
	Image           string
	Dir             string
	Version         string
	Workspace       string
	VarFiles        []string
	Vars            map[string]string
	BackendConfig   map[string]string
	CLIConfigSecret string
	Targets         []string
	Parallelism     int
	Refresh         *bool
	LockTimeout     time.Duration
	SavePlan        *bool
	PlanStore       string
	PluginCache     *bool
	Outputs         []string
}

type terraformSpecWire struct {
	Engine          TerraformEngine   `yaml:"engine,omitempty" json:"engine,omitempty"`
	Mode            DeployMode        `yaml:"mode,omitempty" json:"mode,omitempty"`
	Approve         DeployApproval    `yaml:"approve,omitempty" json:"approve,omitzero"`
	Annotate        *bool             `yaml:"annotate,omitempty" json:"annotate,omitempty"`
	Image           string            `yaml:"image,omitempty" json:"image,omitempty"`
	Dir             string            `yaml:"dir,omitempty" json:"dir,omitempty"`
	Version         string            `yaml:"version,omitempty" json:"version,omitempty"`
	Workspace       string            `yaml:"workspace,omitempty" json:"workspace,omitempty"`
	VarFiles        []string          `yaml:"var_files,omitempty" json:"var_files,omitempty"`
	Vars            map[string]string `yaml:"vars,omitempty" json:"vars,omitempty"`
	BackendConfig   map[string]string `yaml:"backend_config,omitempty" json:"backend_config,omitempty"`
	CLIConfigSecret string            `yaml:"cli_config_secret,omitempty" json:"cli_config_secret,omitempty"`
	Targets         []string          `yaml:"targets,omitempty" json:"targets,omitempty"`
	Parallelism     int               `yaml:"parallelism,omitempty" json:"parallelism,omitempty"`
	Refresh         *bool             `yaml:"refresh,omitempty" json:"refresh,omitempty"`
	LockTimeout     Duration          `yaml:"lock_timeout,omitempty" json:"lock_timeout,omitzero"`
	SavePlan        *bool             `yaml:"save_plan,omitempty" json:"save_plan,omitempty"`
	PlanStore       string            `yaml:"plan_store,omitempty" json:"plan_store,omitempty"`
	PluginCache     *bool             `yaml:"plugin_cache,omitempty" json:"plugin_cache,omitempty"`
	Outputs         []string          `yaml:"outputs,omitempty" json:"outputs,omitempty"`
}

func (s TerraformSpec) toWire() terraformSpecWire {
	return terraformSpecWire{
		Engine: s.Engine, Mode: s.Mode, Approve: s.Approve, Annotate: s.Annotate,
		Image: s.Image, Dir: s.Dir, Version: s.Version, Workspace: s.Workspace,
		VarFiles: s.VarFiles, Vars: s.Vars, BackendConfig: s.BackendConfig,
		CLIConfigSecret: s.CLIConfigSecret, Targets: s.Targets, Parallelism: s.Parallelism,
		Refresh: s.Refresh, LockTimeout: Duration(s.LockTimeout), SavePlan: s.SavePlan,
		PlanStore: s.PlanStore, PluginCache: s.PluginCache, Outputs: s.Outputs,
	}
}

// TerraformBuilder builds a `terraform:` action.
type TerraformBuilder struct {
	taskProps
	spec TerraformSpec
}

// Terraform starts a new TerraformBuilder with the given label and spec.
func Terraform(label string, spec TerraformSpec) *TerraformBuilder {
	b := &TerraformBuilder{spec: spec}
	b.label = label
	return b
}

func (b *TerraformBuilder) Key(k string) *TerraformBuilder   { b.key = k; return b }
func (b *TerraformBuilder) Label(l string) *TerraformBuilder { b.label = l; return b }
func (b *TerraformBuilder) If(expr string) *TerraformBuilder { b.ifExpr = expr; return b }
func (b *TerraformBuilder) Skip(reason string) *TerraformBuilder {
	b.skip = SkipReason(reason)
	return b
}
func (b *TerraformBuilder) SkipBool(v bool) *TerraformBuilder {
	b.skip = SkipBool(v)
	return b
}
func (b *TerraformBuilder) AllowDependencyFailure(v bool) *TerraformBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *TerraformBuilder) Notify(r NotifyRule) *TerraformBuilder {
	b.notify = append(b.notify, r)
	return b
}
func (b *TerraformBuilder) DependsOn(keys ...string) *TerraformBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *TerraformBuilder) DependsOnAllowFailure(key string) *TerraformBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *TerraformBuilder) Branches(patterns ...string) *TerraformBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *TerraformBuilder) EnvVar(k, v string) *TerraformBuilder {
	setStringMap(&b.env, k, v)
	return b
}
func (b *TerraformBuilder) Agent(k, v string) *TerraformBuilder {
	setStringMap(&b.agents, k, v)
	return b
}
func (b *TerraformBuilder) Resources(name string) *TerraformBuilder { b.resources = name; return b }
func (b *TerraformBuilder) Timeout(d time.Duration) *TerraformBuilder {
	b.timeout = Duration(d)
	return b
}
func (b *TerraformBuilder) Priority(p int) *TerraformBuilder { b.priority = &p; return b }
func (b *TerraformBuilder) Matrix(m MatrixConfig) *TerraformBuilder {
	cp := m
	b.matrix = &cp
	return b
}
func (b *TerraformBuilder) Retry(r RetryConfig) *TerraformBuilder { cp := r; b.retry = &cp; return b }
func (b *TerraformBuilder) SoftFail(v bool) *TerraformBuilder     { b.softFail = SoftFailBool(v); return b }
func (b *TerraformBuilder) SoftFailExitCodes(codes ...ExitStatus) *TerraformBuilder {
	b.softFail = SoftFailCodes(codes...)
	return b
}
func (b *TerraformBuilder) Concurrency(limit int, group string) *TerraformBuilder {
	b.concurrency = &limit
	b.concurrencyGroup = group
	return b
}
func (b *TerraformBuilder) Secret(envName, ref string) *TerraformBuilder {
	setStringMap(&b.secrets, envName, ref)
	return b
}
func (b *TerraformBuilder) Variable(envName, ref string) *TerraformBuilder {
	setStringMap(&b.variables, envName, ref)
	return b
}
func (b *TerraformBuilder) Checkout(cfg CheckoutConfig) *TerraformBuilder {
	cp := cfg
	b.checkout = &cp
	return b
}
func (b *TerraformBuilder) Permissions(p Permissions) *TerraformBuilder {
	cp := p
	b.permissions = &cp
	return b
}
func (b *TerraformBuilder) Pull(refs ...StorageRef) *TerraformBuilder {
	b.pull = append(b.pull, refs...)
	return b
}

func (b *TerraformBuilder) actionKey() string           { return b.key }
func (b *TerraformBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *TerraformBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *TerraformBuilder) validateSelf(path string, issues *[]string) {
	b.taskProps.validateTask(path, issues)
	if b.spec.Engine != "" && b.spec.Engine != EngineTerraform && b.spec.Engine != EngineOpenTofu {
		*issues = append(*issues, fmt.Sprintf("%s: invalid terraform.engine %q", path, b.spec.Engine))
	}
	validateDeployMode(path, "terraform", b.spec.Mode, issues)
	if b.spec.Mode == DeployPlan && b.spec.Approve.IsEnabled() {
		*issues = append(*issues, fmt.Sprintf("%s: terraform mode=plan cannot enable approve", path))
	}
	if b.spec.LockTimeout < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: terraform.lock_timeout must not be negative", path))
	}
	if b.spec.Parallelism < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: terraform.parallelism must be >= 1", path))
	}
}
func (b *TerraformBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.taskProps.applyToMap(m)
	m["terraform"] = b.spec.toWire()
	return m
}
