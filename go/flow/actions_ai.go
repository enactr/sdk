package flow

import (
	"encoding/json"
	"fmt"
	"time"
)

// AIMode controls the sandbox capability level of an AI action.
type AIMode string

const (
	AIModeRead   AIMode = "read"
	AIModeMutate AIMode = "mutate"
)

// AIContextValue is either a literal string or a `{from_metadata: key}` reference.
type AIContextValue struct {
	literal      string
	fromMetadata string
}

// Literal creates a literal string AI context value.
func Literal(v string) AIContextValue { return AIContextValue{literal: v} }

// FromMetadata references a run metadata key as an AI context input.
func FromMetadata(key string) AIContextValue { return AIContextValue{fromMetadata: key} }

func (v AIContextValue) toAny() any {
	if v.fromMetadata != "" {
		return map[string]string{"from_metadata": v.fromMetadata}
	}
	return v.literal
}

func (v AIContextValue) MarshalYAML() (any, error) { return v.toAny(), nil }

func (v AIContextValue) MarshalJSON() ([]byte, error) { return json.Marshal(v.toAny()) }

// AISpec configures a kernel-sandboxed `ai:` action.
type AISpec struct {
	Model              string
	Provider           string
	BaseURL            string
	APIKey             string
	Mode               AIMode
	Prompt             string
	PromptFile         string
	Context            map[string]AIContextValue
	Namespaces         []string
	Temperature        *float64
	MaxTokens          int
	MaxTurns           int
	ReasoningEffort    string
	ToolTimeout        time.Duration
	MaxToolOutputBytes int
	MaxWait            time.Duration
	Annotate           *bool
	Image              string
	Kubernetes         *KubernetesAuth
}

type aiSpecWire struct {
	Model              string                    `yaml:"model" json:"model"`
	Provider           string                    `yaml:"provider,omitempty" json:"provider,omitempty"`
	BaseURL            string                    `yaml:"base_url,omitempty" json:"base_url,omitempty"`
	APIKey             string                    `yaml:"api_key,omitempty" json:"api_key,omitempty"`
	Mode               AIMode                    `yaml:"mode,omitempty" json:"mode,omitempty"`
	Prompt             string                    `yaml:"prompt,omitempty" json:"prompt,omitempty"`
	PromptFile         string                    `yaml:"prompt_file,omitempty" json:"prompt_file,omitempty"`
	Context            map[string]AIContextValue `yaml:"context,omitempty" json:"context,omitempty"`
	Namespaces         []string                  `yaml:"namespaces,omitempty" json:"namespaces,omitempty"`
	Temperature        *float64                  `yaml:"temperature,omitempty" json:"temperature,omitempty"`
	MaxTokens          int                       `yaml:"max_tokens,omitempty" json:"max_tokens,omitempty"`
	MaxTurns           int                       `yaml:"max_turns,omitempty" json:"max_turns,omitempty"`
	ReasoningEffort    string                    `yaml:"reasoning_effort,omitempty" json:"reasoning_effort,omitempty"`
	ToolTimeout        Duration                  `yaml:"tool_timeout,omitempty" json:"tool_timeout,omitzero"`
	MaxToolOutputBytes int                       `yaml:"max_tool_output_bytes,omitempty" json:"max_tool_output_bytes,omitempty"`
	MaxWait            Duration                  `yaml:"max_wait,omitempty" json:"max_wait,omitzero"`
	Annotate           *bool                     `yaml:"annotate,omitempty" json:"annotate,omitempty"`
	Image              string                    `yaml:"image,omitempty" json:"image,omitempty"`
	Kubernetes         *KubernetesAuth           `yaml:"kubernetes,omitempty" json:"kubernetes,omitempty"`
}

func (s AISpec) toWire() aiSpecWire {
	return aiSpecWire{
		Model: s.Model, Provider: s.Provider, BaseURL: s.BaseURL, APIKey: s.APIKey,
		Mode: s.Mode, Prompt: s.Prompt, PromptFile: s.PromptFile, Context: s.Context,
		Namespaces: s.Namespaces, Temperature: s.Temperature, MaxTokens: s.MaxTokens,
		MaxTurns: s.MaxTurns, ReasoningEffort: s.ReasoningEffort,
		ToolTimeout: Duration(s.ToolTimeout), MaxToolOutputBytes: s.MaxToolOutputBytes,
		MaxWait: Duration(s.MaxWait), Annotate: s.Annotate, Image: s.Image,
		Kubernetes: s.Kubernetes,
	}
}

// AIBuilder builds an `ai:` action.
type AIBuilder struct {
	taskProps
	spec AISpec
}

// AI starts a new AIBuilder with the given label and spec.
func AI(label string, spec AISpec) *AIBuilder {
	b := &AIBuilder{spec: spec}
	b.label = label
	return b
}

func (b *AIBuilder) Key(k string) *AIBuilder       { b.key = k; return b }
func (b *AIBuilder) Label(l string) *AIBuilder     { b.label = l; return b }
func (b *AIBuilder) If(expr string) *AIBuilder     { b.ifExpr = expr; return b }
func (b *AIBuilder) Skip(reason string) *AIBuilder { b.skip = SkipReason(reason); return b }
func (b *AIBuilder) SkipBool(v bool) *AIBuilder    { b.skip = SkipBool(v); return b }
func (b *AIBuilder) AllowDependencyFailure(v bool) *AIBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *AIBuilder) Notify(r NotifyRule) *AIBuilder { b.notify = append(b.notify, r); return b }
func (b *AIBuilder) DependsOn(keys ...string) *AIBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *AIBuilder) DependsOnAllowFailure(key string) *AIBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *AIBuilder) Branches(patterns ...string) *AIBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *AIBuilder) EnvVar(k, v string) *AIBuilder      { setStringMap(&b.env, k, v); return b }
func (b *AIBuilder) Agent(k, v string) *AIBuilder       { setStringMap(&b.agents, k, v); return b }
func (b *AIBuilder) Resources(name string) *AIBuilder   { b.resources = name; return b }
func (b *AIBuilder) Timeout(d time.Duration) *AIBuilder { b.timeout = Duration(d); return b }
func (b *AIBuilder) Priority(p int) *AIBuilder          { b.priority = &p; return b }
func (b *AIBuilder) Matrix(m MatrixConfig) *AIBuilder   { cp := m; b.matrix = &cp; return b }
func (b *AIBuilder) Retry(r RetryConfig) *AIBuilder     { cp := r; b.retry = &cp; return b }
func (b *AIBuilder) SoftFail(v bool) *AIBuilder         { b.softFail = SoftFailBool(v); return b }
func (b *AIBuilder) SoftFailExitCodes(codes ...ExitStatus) *AIBuilder {
	b.softFail = SoftFailCodes(codes...)
	return b
}
func (b *AIBuilder) Concurrency(limit int, group string) *AIBuilder {
	b.concurrency = &limit
	b.concurrencyGroup = group
	return b
}
func (b *AIBuilder) Secret(envName, ref string) *AIBuilder {
	setStringMap(&b.secrets, envName, ref)
	return b
}
func (b *AIBuilder) Variable(envName, ref string) *AIBuilder {
	setStringMap(&b.variables, envName, ref)
	return b
}
func (b *AIBuilder) Checkout(cfg CheckoutConfig) *AIBuilder {
	cp := cfg
	b.checkout = &cp
	return b
}
func (b *AIBuilder) Permissions(p Permissions) *AIBuilder {
	cp := p
	b.permissions = &cp
	return b
}
func (b *AIBuilder) Pull(refs ...StorageRef) *AIBuilder {
	b.pull = append(b.pull, refs...)
	return b
}

func (b *AIBuilder) actionKey() string           { return b.key }
func (b *AIBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *AIBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *AIBuilder) validateSelf(path string, issues *[]string) {
	b.taskProps.validateTask(path, issues)
	if b.spec.Model == "" {
		*issues = append(*issues, fmt.Sprintf("%s: ai.model is required", path))
	}
	if b.spec.Mode != "" && b.spec.Mode != AIModeRead && b.spec.Mode != AIModeMutate {
		*issues = append(*issues, fmt.Sprintf("%s: invalid ai.mode %q", path, b.spec.Mode))
	}
	if b.spec.MaxWait < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: ai.max_wait must not be negative", path))
	}
	if b.spec.ToolTimeout < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: ai.tool_timeout must not be negative", path))
	}
	if b.spec.MaxTokens < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: ai.max_tokens must be >= 1", path))
	}
	if b.spec.MaxTurns < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: ai.max_turns must be >= 1", path))
	}
	if b.spec.MaxToolOutputBytes < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: ai.max_tool_output_bytes must be >= 1", path))
	}
}
func (b *AIBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.taskProps.applyToMap(m)
	m["ai"] = b.spec.toWire()
	return m
}
