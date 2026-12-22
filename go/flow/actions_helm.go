package flow

import (
	"fmt"
	"time"
)

// HelmRepoAuth configures basic authentication for an HTTP Helm chart repository.
type HelmRepoAuth struct {
	Username string `yaml:"username" json:"username"`
	Password string `yaml:"password" json:"password"`
}

// HelmSpec configures a `helm:` deployment action.
type HelmSpec struct {
	Mode             DeployMode
	Approve          DeployApproval
	Annotate         *bool
	Image            string
	Release          string
	Chart            string
	Repo             string
	RepoAuth         *HelmRepoAuth
	Registry         *RegistryAuth
	Version          string
	Namespace        string
	CreateNamespace  bool
	Values           []string
	Set              map[string]string
	SetString        map[string]string
	Atomic           bool
	Wait             bool
	Timeout          time.Duration
	HistoryMax       *int
	DependencyUpdate bool
	Test             bool
	Kubernetes       *KubernetesAuth
}

type helmSpecWire struct {
	Mode             DeployMode        `yaml:"mode,omitempty" json:"mode,omitempty"`
	Approve          DeployApproval    `yaml:"approve,omitempty" json:"approve,omitzero"`
	Annotate         *bool             `yaml:"annotate,omitempty" json:"annotate,omitempty"`
	Image            string            `yaml:"image,omitempty" json:"image,omitempty"`
	Release          string            `yaml:"release" json:"release"`
	Chart            string            `yaml:"chart" json:"chart"`
	Repo             string            `yaml:"repo,omitempty" json:"repo,omitempty"`
	RepoAuth         *HelmRepoAuth     `yaml:"repo_auth,omitempty" json:"repo_auth,omitempty"`
	Registry         *RegistryAuth     `yaml:"registry,omitempty" json:"registry,omitempty"`
	Version          string            `yaml:"version,omitempty" json:"version,omitempty"`
	Namespace        string            `yaml:"namespace,omitempty" json:"namespace,omitempty"`
	CreateNamespace  bool              `yaml:"create_namespace,omitempty" json:"create_namespace,omitempty"`
	Values           []string          `yaml:"values,omitempty" json:"values,omitempty"`
	Set              map[string]string `yaml:"set,omitempty" json:"set,omitempty"`
	SetString        map[string]string `yaml:"set_string,omitempty" json:"set_string,omitempty"`
	Atomic           bool              `yaml:"atomic,omitempty" json:"atomic,omitempty"`
	Wait             bool              `yaml:"wait,omitempty" json:"wait,omitempty"`
	Timeout          Duration          `yaml:"timeout,omitempty" json:"timeout,omitzero"`
	HistoryMax       *int              `yaml:"history_max,omitempty" json:"history_max,omitempty"`
	DependencyUpdate bool              `yaml:"dependency_update,omitempty" json:"dependency_update,omitempty"`
	Test             bool              `yaml:"test,omitempty" json:"test,omitempty"`
	Kubernetes       *KubernetesAuth   `yaml:"kubernetes,omitempty" json:"kubernetes,omitempty"`
}

func (s HelmSpec) toWire() helmSpecWire {
	return helmSpecWire{
		Mode: s.Mode, Approve: s.Approve, Annotate: s.Annotate, Image: s.Image,
		Release: s.Release, Chart: s.Chart, Repo: s.Repo, RepoAuth: s.RepoAuth,
		Registry: s.Registry, Version: s.Version, Namespace: s.Namespace,
		CreateNamespace: s.CreateNamespace, Values: s.Values, Set: s.Set,
		SetString: s.SetString, Atomic: s.Atomic, Wait: s.Wait,
		Timeout: Duration(s.Timeout), HistoryMax: s.HistoryMax,
		DependencyUpdate: s.DependencyUpdate, Test: s.Test, Kubernetes: s.Kubernetes,
	}
}

// HelmBuilder builds a `helm:` action.
type HelmBuilder struct {
	taskProps
	spec HelmSpec
}

// Helm starts a new HelmBuilder with the given label and spec.
func Helm(label string, spec HelmSpec) *HelmBuilder {
	b := &HelmBuilder{spec: spec}
	b.label = label
	return b
}

func (b *HelmBuilder) Key(k string) *HelmBuilder       { b.key = k; return b }
func (b *HelmBuilder) Label(l string) *HelmBuilder     { b.label = l; return b }
func (b *HelmBuilder) If(expr string) *HelmBuilder     { b.ifExpr = expr; return b }
func (b *HelmBuilder) Skip(reason string) *HelmBuilder { b.skip = SkipReason(reason); return b }
func (b *HelmBuilder) SkipBool(v bool) *HelmBuilder    { b.skip = SkipBool(v); return b }
func (b *HelmBuilder) AllowDependencyFailure(v bool) *HelmBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *HelmBuilder) Notify(r NotifyRule) *HelmBuilder { b.notify = append(b.notify, r); return b }
func (b *HelmBuilder) DependsOn(keys ...string) *HelmBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *HelmBuilder) DependsOnAllowFailure(key string) *HelmBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *HelmBuilder) Branches(patterns ...string) *HelmBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *HelmBuilder) EnvVar(k, v string) *HelmBuilder      { setStringMap(&b.env, k, v); return b }
func (b *HelmBuilder) Agent(k, v string) *HelmBuilder       { setStringMap(&b.agents, k, v); return b }
func (b *HelmBuilder) Resources(name string) *HelmBuilder   { b.resources = name; return b }
func (b *HelmBuilder) Timeout(d time.Duration) *HelmBuilder { b.timeout = Duration(d); return b }
func (b *HelmBuilder) Priority(p int) *HelmBuilder          { b.priority = &p; return b }
func (b *HelmBuilder) Matrix(m MatrixConfig) *HelmBuilder   { cp := m; b.matrix = &cp; return b }
func (b *HelmBuilder) Retry(r RetryConfig) *HelmBuilder     { cp := r; b.retry = &cp; return b }
func (b *HelmBuilder) SoftFail(v bool) *HelmBuilder         { b.softFail = SoftFailBool(v); return b }
func (b *HelmBuilder) SoftFailExitCodes(codes ...ExitStatus) *HelmBuilder {
	b.softFail = SoftFailCodes(codes...)
	return b
}
func (b *HelmBuilder) Concurrency(limit int, group string) *HelmBuilder {
	b.concurrency = &limit
	b.concurrencyGroup = group
	return b
}
func (b *HelmBuilder) Secret(envName, ref string) *HelmBuilder {
	setStringMap(&b.secrets, envName, ref)
	return b
}
func (b *HelmBuilder) Variable(envName, ref string) *HelmBuilder {
	setStringMap(&b.variables, envName, ref)
	return b
}
func (b *HelmBuilder) Checkout(cfg CheckoutConfig) *HelmBuilder {
	cp := cfg
	b.checkout = &cp
	return b
}
func (b *HelmBuilder) Permissions(p Permissions) *HelmBuilder {
	cp := p
	b.permissions = &cp
	return b
}
func (b *HelmBuilder) Pull(refs ...StorageRef) *HelmBuilder {
	b.pull = append(b.pull, refs...)
	return b
}

func (b *HelmBuilder) actionKey() string           { return b.key }
func (b *HelmBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *HelmBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *HelmBuilder) validateSelf(path string, issues *[]string) {
	b.taskProps.validateTask(path, issues)
	if b.spec.Release == "" {
		*issues = append(*issues, fmt.Sprintf("%s: helm.release is required", path))
	}
	if b.spec.Chart == "" {
		*issues = append(*issues, fmt.Sprintf("%s: helm.chart is required", path))
	}
	validateDeployMode(path, "helm", b.spec.Mode, issues)
	if b.spec.Mode == DeployPlan && b.spec.Approve.IsEnabled() {
		*issues = append(*issues, fmt.Sprintf("%s: helm mode=plan cannot enable approve", path))
	}
	if b.spec.Timeout < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: helm.timeout must not be negative", path))
	}
}
func (b *HelmBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.taskProps.applyToMap(m)
	m["helm"] = b.spec.toWire()
	return m
}
