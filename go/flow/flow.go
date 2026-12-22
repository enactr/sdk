package flow

import (
	"bytes"
	"encoding/json"
	"os"

	"gopkg.in/yaml.v3"
)

// Flow is the forward-only authored representation of an Enactr flow definition.
type Flow struct {
	Name        string
	On          *Triggers
	Inputs      map[string]InputSpec
	Uses        string
	Env         map[string]string
	Agents      map[string]string
	Secrets     map[string]string
	Variables   map[string]string
	Storage     *StorageConfig
	Cache       *bool
	Resources   map[string]ResourceSpec
	Metadata    map[string]MetadataImport
	Concurrency *int
	Notify      []NotifyRule
	Checkout    *CheckoutConfig
	Permissions *Permissions
	Actions     []Action
}

type flowDoc struct {
	Name        string                    `yaml:"name,omitempty" json:"name,omitempty"`
	On          *Triggers                 `yaml:"on,omitempty" json:"on,omitempty"`
	Inputs      map[string]InputSpec      `yaml:"inputs,omitempty" json:"inputs,omitempty"`
	Uses        string                    `yaml:"uses,omitempty" json:"uses,omitempty"`
	Env         map[string]string         `yaml:"env,omitempty" json:"env,omitempty"`
	Agents      map[string]string         `yaml:"agents,omitempty" json:"agents,omitempty"`
	Secrets     map[string]string         `yaml:"secrets,omitempty" json:"secrets,omitempty"`
	Variables   map[string]string         `yaml:"variables,omitempty" json:"variables,omitempty"`
	Storage     *StorageConfig            `yaml:"storage,omitempty" json:"storage,omitempty"`
	Cache       *bool                     `yaml:"cache,omitempty" json:"cache,omitempty"`
	Resources   map[string]ResourceSpec   `yaml:"resources,omitempty" json:"resources,omitempty"`
	Metadata    map[string]MetadataImport `yaml:"metadata,omitempty" json:"metadata,omitempty"`
	Concurrency *int                      `yaml:"concurrency,omitempty" json:"concurrency,omitempty"`
	Notify      []NotifyRule              `yaml:"notify,omitempty" json:"notify,omitempty"`
	Checkout    *CheckoutConfig           `yaml:"checkout,omitempty" json:"checkout,omitempty"`
	Permissions *Permissions              `yaml:"permissions,omitempty" json:"permissions,omitempty"`
	Actions     []map[string]any          `yaml:"actions" json:"actions"`
}

func (f *Flow) toDoc() flowDoc {
	acts := make([]map[string]any, 0, len(f.Actions))
	for _, a := range f.Actions {
		if a != nil {
			acts = append(acts, a.toMap())
		}
	}
	return flowDoc{
		Name:        f.Name,
		On:          f.On,
		Inputs:      f.Inputs,
		Uses:        f.Uses,
		Env:         f.Env,
		Agents:      f.Agents,
		Secrets:     f.Secrets,
		Variables:   f.Variables,
		Storage:     f.Storage,
		Cache:       f.Cache,
		Resources:   f.Resources,
		Metadata:    f.Metadata,
		Concurrency: f.Concurrency,
		Notify:      f.Notify,
		Checkout:    f.Checkout,
		Permissions: f.Permissions,
		Actions:     acts,
	}
}

func encodeYAML(v any) ([]byte, error) {
	var buf bytes.Buffer
	enc := yaml.NewEncoder(&buf)
	enc.SetIndent(2)
	if err := enc.Encode(v); err != nil {
		return nil, err
	}
	if err := enc.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// ToYAML validates and serializes the flow to canonical Enactr YAML.
func (f *Flow) ToYAML() ([]byte, error) {
	if err := f.Validate(); err != nil {
		return nil, err
	}
	return encodeYAML(f.toDoc())
}

// ToJSON validates and serializes the flow to canonical JSON.
func (f *Flow) ToJSON() ([]byte, error) {
	if err := f.Validate(); err != nil {
		return nil, err
	}
	return json.MarshalIndent(f.toDoc(), "", "  ")
}

// WriteYAML validates and writes the flow YAML to path.
func (f *Flow) WriteYAML(path string) error {
	data, err := f.ToYAML()
	if err != nil {
		return err
	}
	return os.WriteFile(path, data, 0o644)
}

// ActionsYAML validates and serializes a standalone `actions:` fragment for UploadActions.
func ActionsYAML(actions []Action) ([]byte, error) {
	if err := ValidateActions(actions); err != nil {
		return nil, err
	}
	acts := make([]map[string]any, 0, len(actions))
	for _, a := range actions {
		acts = append(acts, a.toMap())
	}
	return encodeYAML(struct {
		Actions []map[string]any `yaml:"actions"`
	}{Actions: acts})
}

// FlowBuilder constructs a Flow fluently.
type FlowBuilder struct {
	flow Flow
}

// New starts a new FlowBuilder with the given display name.
func New(name string) *FlowBuilder {
	return &FlowBuilder{flow: Flow{Name: name}}
}

func (b *FlowBuilder) On(triggers Triggers) *FlowBuilder {
	t := triggers
	b.flow.On = &t
	return b
}

func (b *FlowBuilder) Input(name string, spec InputSpec) *FlowBuilder {
	if b.flow.Inputs == nil {
		b.flow.Inputs = make(map[string]InputSpec)
	}
	b.flow.Inputs[name] = spec
	return b
}

func (b *FlowBuilder) Uses(image string) *FlowBuilder {
	b.flow.Uses = image
	return b
}

func (b *FlowBuilder) EnvVar(k, v string) *FlowBuilder {
	setStringMap(&b.flow.Env, k, v)
	return b
}

func (b *FlowBuilder) Agent(k, v string) *FlowBuilder {
	setStringMap(&b.flow.Agents, k, v)
	return b
}

func (b *FlowBuilder) Secret(envName, ref string) *FlowBuilder {
	setStringMap(&b.flow.Secrets, envName, ref)
	return b
}

func (b *FlowBuilder) Variable(envName, ref string) *FlowBuilder {
	setStringMap(&b.flow.Variables, envName, ref)
	return b
}

func (b *FlowBuilder) Storage(cfg StorageConfig) *FlowBuilder {
	c := cfg
	b.flow.Storage = &c
	return b
}

func (b *FlowBuilder) Cache(enabled bool) *FlowBuilder {
	b.flow.Cache = &enabled
	return b
}

func (b *FlowBuilder) Resource(name, cpu, memory string) *FlowBuilder {
	if b.flow.Resources == nil {
		b.flow.Resources = make(map[string]ResourceSpec)
	}
	b.flow.Resources[name] = ResourceSpec{CPU: cpu, Memory: memory}
	return b
}

func (b *FlowBuilder) ImportMetadata(alias string, imp MetadataImport) *FlowBuilder {
	if b.flow.Metadata == nil {
		b.flow.Metadata = make(map[string]MetadataImport)
	}
	b.flow.Metadata[alias] = imp
	return b
}

func (b *FlowBuilder) Concurrency(limit int) *FlowBuilder {
	b.flow.Concurrency = &limit
	return b
}

func (b *FlowBuilder) Notify(rule NotifyRule) *FlowBuilder {
	b.flow.Notify = append(b.flow.Notify, rule)
	return b
}

func (b *FlowBuilder) Checkout(cfg CheckoutConfig) *FlowBuilder {
	c := cfg
	b.flow.Checkout = &c
	return b
}

func (b *FlowBuilder) Permissions(p Permissions) *FlowBuilder {
	cp := p
	b.flow.Permissions = &cp
	return b
}

func (b *FlowBuilder) Add(actions ...Action) *FlowBuilder {
	b.flow.Actions = append(b.flow.Actions, actions...)
	return b
}

func (b *FlowBuilder) Build() *Flow {
	cp := b.flow
	return &cp
}

func (b *FlowBuilder) Validate() error { return b.Build().Validate() }

func (b *FlowBuilder) ToYAML() ([]byte, error) { return b.Build().ToYAML() }

func (b *FlowBuilder) ToJSON() ([]byte, error) { return b.Build().ToJSON() }

func (b *FlowBuilder) WriteYAML(path string) error { return b.Build().WriteYAML(path) }
