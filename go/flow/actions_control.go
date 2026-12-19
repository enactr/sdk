package flow

import "fmt"

// GroupBuilder builds a parallel child `group:` action.
type GroupBuilder struct {
	commonProps
	group   string
	actions []Action
	agents  map[string]string
}

// Group starts a new parallel action group.
func Group(label string, actions ...Action) *GroupBuilder {
	return &GroupBuilder{group: label, actions: actions}
}

func (b *GroupBuilder) Key(k string) *GroupBuilder       { b.key = k; return b }
func (b *GroupBuilder) Label(l string) *GroupBuilder     { b.label = l; return b }
func (b *GroupBuilder) If(expr string) *GroupBuilder     { b.ifExpr = expr; return b }
func (b *GroupBuilder) Skip(reason string) *GroupBuilder { b.skip = SkipReason(reason); return b }
func (b *GroupBuilder) SkipBool(v bool) *GroupBuilder    { b.skip = SkipBool(v); return b }
func (b *GroupBuilder) AllowDependencyFailure(v bool) *GroupBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *GroupBuilder) Notify(r NotifyRule) *GroupBuilder { b.notify = append(b.notify, r); return b }
func (b *GroupBuilder) DependsOn(keys ...string) *GroupBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *GroupBuilder) DependsOnAllowFailure(key string) *GroupBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *GroupBuilder) Branches(patterns ...string) *GroupBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *GroupBuilder) Add(actions ...Action) *GroupBuilder {
	b.actions = append(b.actions, actions...)
	return b
}
func (b *GroupBuilder) Agent(k, v string) *GroupBuilder {
	setStringMap(&b.agents, k, v)
	return b
}

func (b *GroupBuilder) actionKey() string           { return b.key }
func (b *GroupBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *GroupBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *GroupBuilder) validateSelf(path string, issues *[]string) {
	if len(b.actions) == 0 {
		*issues = append(*issues, fmt.Sprintf("%s: group must contain at least one action", path))
	}
	for i, child := range b.actions {
		if _, isGroup := child.(*GroupBuilder); isGroup {
			*issues = append(*issues, fmt.Sprintf("%s.actions[%d]: nested group actions are not allowed", path, i))
		}
	}
}
func (b *GroupBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.commonProps.applyToMap(m)
	m["group"] = b.group
	if len(b.agents) > 0 {
		m["agents"] = b.agents
	}
	children := make([]map[string]any, 0, len(b.actions))
	for _, a := range b.actions {
		if a != nil {
			children = append(children, a.toMap())
		}
	}
	m["actions"] = children
	return m
}

// WaitBuilder builds an explicit `wait:` convergence barrier.
type WaitBuilder struct {
	commonProps
	waitLabel         *string
	continueOnFailure *bool
}

// Wait starts a new explicit convergence barrier (`wait: null`).
func Wait() *WaitBuilder { return &WaitBuilder{} }

func (b *WaitBuilder) Key(k string) *WaitBuilder       { b.key = k; return b }
func (b *WaitBuilder) Label(l string) *WaitBuilder     { b.waitLabel = &l; return b }
func (b *WaitBuilder) If(expr string) *WaitBuilder     { b.ifExpr = expr; return b }
func (b *WaitBuilder) Skip(reason string) *WaitBuilder { b.skip = SkipReason(reason); return b }
func (b *WaitBuilder) SkipBool(v bool) *WaitBuilder    { b.skip = SkipBool(v); return b }
func (b *WaitBuilder) AllowDependencyFailure(v bool) *WaitBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *WaitBuilder) Notify(r NotifyRule) *WaitBuilder { b.notify = append(b.notify, r); return b }
func (b *WaitBuilder) DependsOn(keys ...string) *WaitBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *WaitBuilder) DependsOnAllowFailure(key string) *WaitBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *WaitBuilder) Branches(patterns ...string) *WaitBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *WaitBuilder) ContinueOnFailure(v bool) *WaitBuilder {
	b.continueOnFailure = &v
	return b
}

func (b *WaitBuilder) actionKey() string              { return b.key }
func (b *WaitBuilder) actionDeps() []DependencyRef    { return b.dependsOn }
func (b *WaitBuilder) actionNotify() []NotifyRule     { return b.notify }
func (b *WaitBuilder) validateSelf(string, *[]string) {}
func (b *WaitBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.commonProps.applyToMap(m)
	if b.waitLabel != nil {
		m["wait"] = *b.waitLabel
	} else {
		m["wait"] = nil
	}
	if b.continueOnFailure != nil {
		m["continue_on_failure"] = *b.continueOnFailure
	}
	return m
}

// BlockBuilder builds a manual approval `block:` gate.
type BlockBuilder struct {
	commonProps
	block  string
	prompt string
}

// Block starts a manual approval gate with the given label.
func Block(label string) *BlockBuilder { return &BlockBuilder{block: label} }

func (b *BlockBuilder) Key(k string) *BlockBuilder       { b.key = k; return b }
func (b *BlockBuilder) Label(l string) *BlockBuilder     { b.label = l; return b }
func (b *BlockBuilder) If(expr string) *BlockBuilder     { b.ifExpr = expr; return b }
func (b *BlockBuilder) Skip(reason string) *BlockBuilder { b.skip = SkipReason(reason); return b }
func (b *BlockBuilder) SkipBool(v bool) *BlockBuilder    { b.skip = SkipBool(v); return b }
func (b *BlockBuilder) AllowDependencyFailure(v bool) *BlockBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *BlockBuilder) Notify(r NotifyRule) *BlockBuilder { b.notify = append(b.notify, r); return b }
func (b *BlockBuilder) DependsOn(keys ...string) *BlockBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *BlockBuilder) DependsOnAllowFailure(key string) *BlockBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *BlockBuilder) Branches(patterns ...string) *BlockBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *BlockBuilder) Prompt(p string) *BlockBuilder { b.prompt = p; return b }

func (b *BlockBuilder) actionKey() string           { return b.key }
func (b *BlockBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *BlockBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *BlockBuilder) validateSelf(path string, issues *[]string) {
	if b.block == "" {
		*issues = append(*issues, fmt.Sprintf("%s: block label is required", path))
	}
}
func (b *BlockBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.commonProps.applyToMap(m)
	m["block"] = b.block
	if b.prompt != "" {
		m["prompt"] = b.prompt
	}
	return m
}

// InputBuilder builds a typed operator `input:` gate.
type InputBuilder struct {
	commonProps
	input  string
	prompt string
	fields map[string]InputSpec
}

// Input starts a typed operator input gate with the given label.
func Input(label string) *InputBuilder { return &InputBuilder{input: label} }

func (b *InputBuilder) Key(k string) *InputBuilder       { b.key = k; return b }
func (b *InputBuilder) Label(l string) *InputBuilder     { b.label = l; return b }
func (b *InputBuilder) If(expr string) *InputBuilder     { b.ifExpr = expr; return b }
func (b *InputBuilder) Skip(reason string) *InputBuilder { b.skip = SkipReason(reason); return b }
func (b *InputBuilder) SkipBool(v bool) *InputBuilder    { b.skip = SkipBool(v); return b }
func (b *InputBuilder) AllowDependencyFailure(v bool) *InputBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *InputBuilder) Notify(r NotifyRule) *InputBuilder { b.notify = append(b.notify, r); return b }
func (b *InputBuilder) DependsOn(keys ...string) *InputBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *InputBuilder) DependsOnAllowFailure(key string) *InputBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *InputBuilder) Branches(patterns ...string) *InputBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *InputBuilder) Prompt(p string) *InputBuilder { b.prompt = p; return b }
func (b *InputBuilder) Field(name string, spec InputSpec) *InputBuilder {
	if b.fields == nil {
		b.fields = make(map[string]InputSpec)
	}
	b.fields[name] = spec
	return b
}

func (b *InputBuilder) actionKey() string           { return b.key }
func (b *InputBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *InputBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *InputBuilder) validateSelf(path string, issues *[]string) {
	if b.input == "" {
		*issues = append(*issues, fmt.Sprintf("%s: input label is required", path))
	}
	if len(b.fields) > MaxInputs {
		*issues = append(*issues, fmt.Sprintf("%s: input gate declares %d fields (max %d)", path, len(b.fields), MaxInputs))
	}
}
func (b *InputBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.commonProps.applyToMap(m)
	m["input"] = b.input
	if b.prompt != "" {
		m["prompt"] = b.prompt
	}
	if len(b.fields) > 0 {
		m["fields"] = b.fields
	}
	return m
}

// TriggerRunConfig configures the downstream run launched by a `trigger:` action.
type TriggerRunConfig struct {
	Branch   string            `yaml:"branch,omitempty" json:"branch,omitempty"`
	Commit   string            `yaml:"commit,omitempty" json:"commit,omitempty"`
	Message  string            `yaml:"message,omitempty" json:"message,omitempty"`
	Env      map[string]string `yaml:"env,omitempty" json:"env,omitempty"`
	MetaData map[string]string `yaml:"meta_data,omitempty" json:"meta_data,omitempty"`
}

// TriggerBuilder builds a downstream `trigger:` action.
type TriggerBuilder struct {
	commonProps
	trigger  string
	async    *bool
	run      *TriggerRunConfig
	softFail SoftFail
}

// Trigger starts a downstream flow trigger action.
func Trigger(flowRef string) *TriggerBuilder { return &TriggerBuilder{trigger: flowRef} }

func (b *TriggerBuilder) Key(k string) *TriggerBuilder       { b.key = k; return b }
func (b *TriggerBuilder) Label(l string) *TriggerBuilder     { b.label = l; return b }
func (b *TriggerBuilder) If(expr string) *TriggerBuilder     { b.ifExpr = expr; return b }
func (b *TriggerBuilder) Skip(reason string) *TriggerBuilder { b.skip = SkipReason(reason); return b }
func (b *TriggerBuilder) SkipBool(v bool) *TriggerBuilder    { b.skip = SkipBool(v); return b }
func (b *TriggerBuilder) AllowDependencyFailure(v bool) *TriggerBuilder {
	b.allowDependencyFailure = &v
	return b
}
func (b *TriggerBuilder) Notify(r NotifyRule) *TriggerBuilder {
	b.notify = append(b.notify, r)
	return b
}
func (b *TriggerBuilder) DependsOn(keys ...string) *TriggerBuilder {
	for _, k := range keys {
		b.dependsOn = append(b.dependsOn, DependencyRef{Action: k})
	}
	return b
}
func (b *TriggerBuilder) DependsOnAllowFailure(key string) *TriggerBuilder {
	b.dependsOn = append(b.dependsOn, DependencyRef{Action: key, AllowFailure: true})
	return b
}
func (b *TriggerBuilder) Branches(patterns ...string) *TriggerBuilder {
	b.branches = append(b.branches, patterns...)
	return b
}
func (b *TriggerBuilder) Async(v bool) *TriggerBuilder { b.async = &v; return b }
func (b *TriggerBuilder) Run(cfg TriggerRunConfig) *TriggerBuilder {
	cp := cfg
	b.run = &cp
	return b
}
func (b *TriggerBuilder) SoftFail(v bool) *TriggerBuilder {
	b.softFail = SoftFailBool(v)
	return b
}
func (b *TriggerBuilder) SoftFailExitCodes(codes ...ExitStatus) *TriggerBuilder {
	b.softFail = SoftFailCodes(codes...)
	return b
}

func (b *TriggerBuilder) actionKey() string           { return b.key }
func (b *TriggerBuilder) actionDeps() []DependencyRef { return b.dependsOn }
func (b *TriggerBuilder) actionNotify() []NotifyRule  { return b.notify }
func (b *TriggerBuilder) validateSelf(path string, issues *[]string) {
	if b.trigger == "" {
		*issues = append(*issues, fmt.Sprintf("%s: trigger flow reference is required", path))
	}
}
func (b *TriggerBuilder) toMap() map[string]any {
	m := make(map[string]any)
	b.commonProps.applyToMap(m)
	m["trigger"] = b.trigger
	if b.async != nil {
		m["async"] = *b.async
	}
	if b.run != nil {
		m["run"] = b.run
	}
	if !b.softFail.IsZero() {
		m["soft_fail"] = b.softFail
	}
	return m
}
