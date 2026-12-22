package flow

import (
	"fmt"
	"time"
)

// KustomizeImage configures an image override for Kustomize.
type KustomizeImage struct {
	Name    string `yaml:"name" json:"name"`
	NewName string `yaml:"new_name,omitempty" json:"new_name,omitempty"`
	NewTag  string `yaml:"new_tag,omitempty" json:"new_tag,omitempty"`
	Digest  string `yaml:"digest,omitempty" json:"digest,omitempty"`
}

// KustomizeSpec configures a `kustomize:` action.
type KustomizeSpec struct {
	Mode           DeployMode
	Approve        DeployApproval
	Annotate       *bool
	Image          string
	Path           string
	Namespace      string
	Images         []KustomizeImage
	ServerSide     bool
	ForceConflicts bool
	FieldManager   string
	Prune          string
	EnableHelm     bool
	WaitFor        []string
	Timeout        time.Duration
	Kubernetes     *KubernetesAuth
}

type kustomizeSpecWire struct {
	Mode           DeployMode       `yaml:"mode,omitempty" json:"mode,omitempty"`
	Approve        DeployApproval   `yaml:"approve,omitempty" json:"approve,omitzero"`
	Annotate       *bool            `yaml:"annotate,omitempty" json:"annotate,omitempty"`
	Image          string           `yaml:"image,omitempty" json:"image,omitempty"`
	Path           string           `yaml:"path,omitempty" json:"path,omitempty"`
	Namespace      string           `yaml:"namespace,omitempty" json:"namespace,omitempty"`
	Images         []KustomizeImage `yaml:"images,omitempty" json:"images,omitempty"`
	ServerSide     bool             `yaml:"server_side,omitempty" json:"server_side,omitempty"`
	ForceConflicts bool             `yaml:"force_conflicts,omitempty" json:"force_conflicts,omitempty"`
	FieldManager   string           `yaml:"field_manager,omitempty" json:"field_manager,omitempty"`
	Prune          string           `yaml:"prune,omitempty" json:"prune,omitempty"`
	EnableHelm     bool             `yaml:"enable_helm,omitempty" json:"enable_helm,omitempty"`
	WaitFor        []string         `yaml:"wait_for,omitempty" json:"wait_for,omitempty"`
	Timeout        Duration         `yaml:"timeout,omitempty" json:"timeout,omitzero"`
	Kubernetes     *KubernetesAuth  `yaml:"kubernetes,omitempty" json:"kubernetes,omitempty"`
}

func (s KustomizeSpec) toWire() kustomizeSpecWire {
	return kustomizeSpecWire{
		Mode: s.Mode, Approve: s.Approve, Annotate: s.Annotate, Image: s.Image,
		Path: s.Path, Namespace: s.Namespace, Images: s.Images,
		ServerSide: s.ServerSide, ForceConflicts: s.ForceConflicts,
		FieldManager: s.FieldManager, Prune: s.Prune, EnableHelm: s.EnableHelm,
		WaitFor: s.WaitFor, Timeout: Duration(s.Timeout), Kubernetes: s.Kubernetes,
	}
}

// KustomizeBuilder builds a `kustomize:` action.
type KustomizeBuilder struct {
	taskProps
	spec KustomizeSpec
}

// Kustomize starts a new KustomizeBuilder with the given label and spec.
func Kustomize(label string, spec KustomizeSpec) *KustomizeBuilder {
	b := &KustomizeBuilder{spec: spec}
	b.label = label
	return b
}

func (b *KustomizeBuilder) Key(k string) *KustomizeBuilder   { b.key = k; return b }
func (b *KustomizeBuilder) Label(l string) *KustomizeBuilder { b.label = l; return b }
func (b *KustomizeBuilder) If(expr string) *KustomizeBuilder { b.ifExpr = expr; return b }
func (b *KustomizeBuilder) Skip(reason string) *KustomizeBuilder {
	b.skip = SkipReason(reason)
	return b
}
func (b *KustomizeBuilder) SkipBool(v bool) *KustomizeBuilder {
	b.skip = SkipBool(v)
	return b
}
func (b *KustomizeBuilder) AllowDependencyFailure(v bool) *KustomizeBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *KustomizeBuilder) Notify(r NotifyRule) *KustomizeBuilder {
	b.notify = append(b.notify, r)
	return b
}
func (b *KustomizeBuilder) DependsOn(keys ...string) *KustomizeBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *KustomizeBuilder) DependsOnAllowFailure(key string) *KustomizeBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *KustomizeBuilder) Branches(patterns ...string) *KustomizeBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *KustomizeBuilder) EnvVar(k, v string) *KustomizeBuilder {
	setStringMap(&b.env, k, v)
	return b
}
func (b *KustomizeBuilder) Agent(k, v string) *KustomizeBuilder {
	setStringMap(&b.agents, k, v)
	return b
}
func (b *KustomizeBuilder) Resources(name string) *KustomizeBuilder { b.resources = name; return b }
func (b *KustomizeBuilder) Timeout(d time.Duration) *KustomizeBuilder {
	b.timeout = Duration(d)
	return b
}
func (b *KustomizeBuilder) Priority(p int) *KustomizeBuilder { b.priority = &p; return b }
func (b *KustomizeBuilder) Matrix(m MatrixConfig) *KustomizeBuilder {
	cp := m
	b.matrix = &cp
	return b
}
func (b *KustomizeBuilder) Retry(r RetryConfig) *KustomizeBuilder { cp := r; b.retry = &cp; return b }
func (b *KustomizeBuilder) SoftFail(v bool) *KustomizeBuilder     { b.softFail = SoftFailBool(v); return b }
func (b *KustomizeBuilder) SoftFailExitCodes(codes ...ExitStatus) *KustomizeBuilder {
	b.softFail = SoftFailCodes(codes...)
	return b
}
func (b *KustomizeBuilder) Concurrency(limit int, group string) *KustomizeBuilder {
	b.concurrency = &limit
	b.concurrencyGroup = group
	return b
}
func (b *KustomizeBuilder) Secret(envName, ref string) *KustomizeBuilder {
	setStringMap(&b.secrets, envName, ref)
	return b
}
func (b *KustomizeBuilder) Variable(envName, ref string) *KustomizeBuilder {
	setStringMap(&b.variables, envName, ref)
	return b
}
func (b *KustomizeBuilder) Checkout(cfg CheckoutConfig) *KustomizeBuilder {
	cp := cfg
	b.checkout = &cp
	return b
}
func (b *KustomizeBuilder) Permissions(p Permissions) *KustomizeBuilder {
	cp := p
	b.permissions = &cp
	return b
}
func (b *KustomizeBuilder) Pull(refs ...StorageRef) *KustomizeBuilder {
	b.pull = append(b.pull, refs...)
	return b
}

func (b *KustomizeBuilder) actionKey() string           { return b.key }
func (b *KustomizeBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *KustomizeBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *KustomizeBuilder) validateSelf(path string, issues *[]string) {
	b.taskProps.validateTask(path, issues)
	validateDeployMode(path, "kustomize", b.spec.Mode, issues)
	if b.spec.Mode == DeployPlan && b.spec.Approve.IsEnabled() {
		*issues = append(*issues, fmt.Sprintf("%s: kustomize mode=plan cannot enable approve", path))
	}
	if b.spec.Timeout < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: kustomize.timeout must not be negative", path))
	}
}
func (b *KustomizeBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.taskProps.applyToMap(m)
	m["kustomize"] = b.spec.toWire()
	return m
}
