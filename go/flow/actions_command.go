package flow

import (
	"encoding/json"
	"fmt"
	"time"
)

// CommandBuilder builds a `command:` action.
type CommandBuilder struct {
	taskProps
	commands    []string
	singleCmd   bool
	uses        string
	remote      string
	parallelism int
	args        map[string]string
	push        []StorageRef
}

// Command starts a new CommandBuilder with the given label.
func Command(label string) *CommandBuilder {
	b := &CommandBuilder{}
	b.label = label
	return b
}

func (b *CommandBuilder) Key(k string) *CommandBuilder   { b.key = k; return b }
func (b *CommandBuilder) Label(l string) *CommandBuilder { b.label = l; return b }
func (b *CommandBuilder) If(expr string) *CommandBuilder { b.ifExpr = expr; return b }
func (b *CommandBuilder) Skip(reason string) *CommandBuilder {
	b.skip = SkipReason(reason)
	return b
}
func (b *CommandBuilder) SkipBool(v bool) *CommandBuilder {
	b.skip = SkipBool(v)
	return b
}
func (b *CommandBuilder) AllowDependencyFailure(v bool) *CommandBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *CommandBuilder) Notify(r NotifyRule) *CommandBuilder {
	b.notify = append(b.notify, r)
	return b
}
func (b *CommandBuilder) DependsOn(keys ...string) *CommandBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *CommandBuilder) DependsOnAllowFailure(key string) *CommandBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *CommandBuilder) Branches(patterns ...string) *CommandBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *CommandBuilder) Run(cmd string) *CommandBuilder {
	b.commands = []string{cmd}
	b.singleCmd = true
	return b
}
func (b *CommandBuilder) RunLines(cmds ...string) *CommandBuilder {
	b.commands = append(b.commands, cmds...)
	b.singleCmd = false
	return b
}
func (b *CommandBuilder) Uses(image string) *CommandBuilder     { b.uses = image; return b }
func (b *CommandBuilder) Remote(addr string) *CommandBuilder    { b.remote = addr; return b }
func (b *CommandBuilder) EnvVar(k, v string) *CommandBuilder    { setStringMap(&b.env, k, v); return b }
func (b *CommandBuilder) Agent(k, v string) *CommandBuilder     { setStringMap(&b.agents, k, v); return b }
func (b *CommandBuilder) Resources(name string) *CommandBuilder { b.resources = name; return b }
func (b *CommandBuilder) Timeout(d time.Duration) *CommandBuilder {
	b.timeout = Duration(d)
	return b
}
func (b *CommandBuilder) Priority(p int) *CommandBuilder    { b.priority = &p; return b }
func (b *CommandBuilder) Parallelism(n int) *CommandBuilder { b.parallelism = n; return b }
func (b *CommandBuilder) Matrix(m MatrixConfig) *CommandBuilder {
	cp := m
	b.matrix = &cp
	return b
}
func (b *CommandBuilder) Retry(r RetryConfig) *CommandBuilder {
	cp := r
	b.retry = &cp
	return b
}
func (b *CommandBuilder) SoftFail(v bool) *CommandBuilder {
	b.softFail = SoftFailBool(v)
	return b
}
func (b *CommandBuilder) SoftFailExitCodes(codes ...ExitStatus) *CommandBuilder {
	b.softFail = SoftFailCodes(codes...)
	return b
}
func (b *CommandBuilder) Concurrency(limit int, group string) *CommandBuilder {
	b.concurrency = &limit
	b.concurrencyGroup = group
	return b
}
func (b *CommandBuilder) Secret(envName, ref string) *CommandBuilder {
	setStringMap(&b.secrets, envName, ref)
	return b
}
func (b *CommandBuilder) Variable(envName, ref string) *CommandBuilder {
	setStringMap(&b.variables, envName, ref)
	return b
}
func (b *CommandBuilder) Arg(k, v string) *CommandBuilder {
	setStringMap(&b.args, k, v)
	return b
}
func (b *CommandBuilder) Checkout(cfg CheckoutConfig) *CommandBuilder {
	cp := cfg
	b.checkout = &cp
	return b
}
func (b *CommandBuilder) Permissions(p Permissions) *CommandBuilder {
	cp := p
	b.permissions = &cp
	return b
}
func (b *CommandBuilder) Pull(refs ...StorageRef) *CommandBuilder {
	b.pull = append(b.pull, refs...)
	return b
}
func (b *CommandBuilder) Push(refs ...StorageRef) *CommandBuilder {
	b.push = append(b.push, refs...)
	return b
}

func (b *CommandBuilder) actionKey() string           { return b.key }
func (b *CommandBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *CommandBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *CommandBuilder) validateSelf(path string, issues *[]string) {
	b.taskProps.validateTask(path, issues)
	if len(b.commands) == 0 {
		*issues = append(*issues, fmt.Sprintf("%s: command action must specify at least one command", path))
	}
	if b.uses != "" && b.remote != "" {
		*issues = append(*issues, fmt.Sprintf("%s: uses and remote are mutually exclusive", path))
	}
	if b.parallelism < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: parallelism must be >= 1", path))
	}
}
func (b *CommandBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.taskProps.applyToMap(m)
	if b.singleCmd && len(b.commands) == 1 {
		m["command"] = b.commands[0]
	} else if len(b.commands) > 0 {
		m["command"] = b.commands
	}
	if b.uses != "" {
		m["uses"] = b.uses
	}
	if b.remote != "" {
		m["remote"] = b.remote
	}
	if b.parallelism > 0 {
		m["parallelism"] = b.parallelism
	}
	if len(b.args) > 0 {
		m["args"] = b.args
	}
	if len(b.push) > 0 {
		m["push"] = b.push
	}
	return m
}

// CacheMode selects BuildKit cache mode.
type CacheMode string

const (
	CacheRegistry CacheMode = "registry"
	CacheLocal    CacheMode = "local"
	CacheNone     CacheMode = "none"
)

// BuildkitTLS configures mTLS for a remote BuildKit daemon.
type BuildkitTLS struct {
	CA         string `yaml:"ca" json:"ca"`
	Cert       string `yaml:"cert" json:"cert"`
	Key        string `yaml:"key" json:"key"`
	ServerName string `yaml:"servername,omitempty" json:"servername,omitempty"`
}

// BuildkitConfig configures BuildKit address or structured multi-arch endpoints.
type BuildkitConfig struct {
	Addr      string            `yaml:"addr,omitempty" json:"addr,omitempty"`
	Endpoints map[string]string `yaml:"endpoints,omitempty" json:"endpoints,omitempty"`
	TLS       *BuildkitTLS      `yaml:"tls,omitempty" json:"tls,omitempty"`
	shortAddr bool
}

// BuildkitAddr creates a shorthand string BuildKit address config.
func BuildkitAddr(addr string) *BuildkitConfig {
	return &BuildkitConfig{Addr: addr, shortAddr: true}
}

func (c BuildkitConfig) MarshalYAML() (any, error) {
	if c.shortAddr && len(c.Endpoints) == 0 && c.TLS == nil {
		return c.Addr, nil
	}
	type plain BuildkitConfig
	return plain(c), nil
}

func (c BuildkitConfig) MarshalJSON() ([]byte, error) {
	v, err := c.MarshalYAML()
	if err != nil {
		return nil, err
	}
	return json.Marshal(v)
}

// BuildSpec configures a container image `build:` action.
type BuildSpec struct {
	Context    string            `yaml:"context,omitempty" json:"context,omitempty"`
	Dockerfile string            `yaml:"dockerfile,omitempty" json:"dockerfile,omitempty"`
	Target     string            `yaml:"target,omitempty" json:"target,omitempty"`
	Platforms  []string          `yaml:"platforms,omitempty" json:"platforms,omitempty"`
	Tags       []string          `yaml:"tags,omitempty" json:"tags,omitempty"`
	Args       map[string]string `yaml:"args,omitempty" json:"args,omitempty"`
	Secrets    []string          `yaml:"secrets,omitempty" json:"secrets,omitempty"`
	Registry   *RegistryAuth     `yaml:"registry,omitempty" json:"registry,omitempty"`
	Cache      CacheMode         `yaml:"cache,omitempty" json:"cache,omitempty"`
	Push       bool              `yaml:"push,omitempty" json:"push,omitempty"`
	Provenance string            `yaml:"provenance,omitempty" json:"provenance,omitempty"`
	SBOM       bool              `yaml:"sbom,omitempty" json:"sbom,omitempty"`
	Buildkit   *BuildkitConfig   `yaml:"buildkit,omitempty" json:"buildkit,omitempty"`
}

// BuildBuilder builds a `build:` action.
type BuildBuilder struct {
	taskProps
	spec BuildSpec
}

// Build starts a new BuildBuilder with the given label and spec.
func Build(label string, spec BuildSpec) *BuildBuilder {
	b := &BuildBuilder{spec: spec}
	b.label = label
	return b
}

func (b *BuildBuilder) Key(k string) *BuildBuilder   { b.key = k; return b }
func (b *BuildBuilder) Label(l string) *BuildBuilder { b.label = l; return b }
func (b *BuildBuilder) If(expr string) *BuildBuilder { b.ifExpr = expr; return b }
func (b *BuildBuilder) Skip(reason string) *BuildBuilder {
	b.skip = SkipReason(reason)
	return b
}
func (b *BuildBuilder) SkipBool(v bool) *BuildBuilder {
	b.skip = SkipBool(v)
	return b
}
func (b *BuildBuilder) AllowDependencyFailure(v bool) *BuildBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *BuildBuilder) Notify(r NotifyRule) *BuildBuilder {
	b.notify = append(b.notify, r)
	return b
}
func (b *BuildBuilder) DependsOn(keys ...string) *BuildBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *BuildBuilder) DependsOnAllowFailure(key string) *BuildBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *BuildBuilder) Branches(patterns ...string) *BuildBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *BuildBuilder) EnvVar(k, v string) *BuildBuilder      { setStringMap(&b.env, k, v); return b }
func (b *BuildBuilder) Agent(k, v string) *BuildBuilder       { setStringMap(&b.agents, k, v); return b }
func (b *BuildBuilder) Resources(name string) *BuildBuilder   { b.resources = name; return b }
func (b *BuildBuilder) Timeout(d time.Duration) *BuildBuilder { b.timeout = Duration(d); return b }
func (b *BuildBuilder) Priority(p int) *BuildBuilder          { b.priority = &p; return b }
func (b *BuildBuilder) Matrix(m MatrixConfig) *BuildBuilder   { cp := m; b.matrix = &cp; return b }
func (b *BuildBuilder) Retry(r RetryConfig) *BuildBuilder     { cp := r; b.retry = &cp; return b }
func (b *BuildBuilder) SoftFail(v bool) *BuildBuilder         { b.softFail = SoftFailBool(v); return b }
func (b *BuildBuilder) SoftFailExitCodes(codes ...ExitStatus) *BuildBuilder {
	b.softFail = SoftFailCodes(codes...)
	return b
}
func (b *BuildBuilder) Concurrency(limit int, group string) *BuildBuilder {
	b.concurrency = &limit
	b.concurrencyGroup = group
	return b
}
func (b *BuildBuilder) Secret(envName, ref string) *BuildBuilder {
	setStringMap(&b.secrets, envName, ref)
	return b
}
func (b *BuildBuilder) Variable(envName, ref string) *BuildBuilder {
	setStringMap(&b.variables, envName, ref)
	return b
}
func (b *BuildBuilder) Checkout(cfg CheckoutConfig) *BuildBuilder {
	cp := cfg
	b.checkout = &cp
	return b
}
func (b *BuildBuilder) Permissions(p Permissions) *BuildBuilder {
	cp := p
	b.permissions = &cp
	return b
}
func (b *BuildBuilder) Pull(refs ...StorageRef) *BuildBuilder {
	b.pull = append(b.pull, refs...)
	return b
}

func (b *BuildBuilder) actionKey() string           { return b.key }
func (b *BuildBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *BuildBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *BuildBuilder) validateSelf(path string, issues *[]string) {
	b.taskProps.validateTask(path, issues)
	if b.spec.Cache != "" && b.spec.Cache != CacheRegistry && b.spec.Cache != CacheLocal && b.spec.Cache != CacheNone {
		*issues = append(*issues, fmt.Sprintf("%s: invalid build.cache %q", path, b.spec.Cache))
	}
}
func (b *BuildBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.taskProps.applyToMap(m)
	m["build"] = b.spec
	return m
}
