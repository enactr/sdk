package flow

import (
	"encoding/json"
	"fmt"
	"strings"
	"time"
)

// Duration represents a non-negative duration serialized as whole hours, minutes,
// and seconds (e.g. "90s", "20m", "1h30m") matching ^([0-9]+[hms])+$.
type Duration time.Duration

// IsZero reports whether the duration is zero.
func (d Duration) IsZero() bool { return d == 0 }

// String formats the duration in Enactr canonical duration syntax.
func (d Duration) String() string {
	td := time.Duration(d)
	if td <= 0 {
		return ""
	}
	totalSecs := int64(td / time.Second)
	if totalSecs == 0 {
		totalSecs = 1
	}
	h := totalSecs / 3600
	m := (totalSecs % 3600) / 60
	s := totalSecs % 60
	var b strings.Builder
	if h > 0 {
		fmt.Fprintf(&b, "%dh", h)
	}
	if m > 0 {
		fmt.Fprintf(&b, "%dm", m)
	}
	if s > 0 {
		fmt.Fprintf(&b, "%ds", s)
	}
	return b.String()
}

// MarshalYAML encodes Duration as an Enactr duration string.
func (d Duration) MarshalYAML() (any, error) {
	if d == 0 {
		return nil, nil
	}
	return d.String(), nil
}

// MarshalJSON encodes Duration as a JSON string.
func (d Duration) MarshalJSON() ([]byte, error) { return json.Marshal(d.String()) }

// DependencyRef references an upstream action key, optionally allowing its failure.
type DependencyRef struct {
	Action       string
	AllowFailure bool
}

// MarshalYAML emits a plain string when AllowFailure is false, or an object otherwise.
func (d DependencyRef) MarshalYAML() (any, error) {
	if !d.AllowFailure {
		return d.Action, nil
	}
	return map[string]any{"action": d.Action, "allow_failure": true}, nil
}

// MarshalJSON matches the YAML encoding.
func (d DependencyRef) MarshalJSON() ([]byte, error) {
	v, err := d.MarshalYAML()
	if err != nil {
		return nil, err
	}
	return json.Marshal(v)
}

// Skip represents either a boolean skip toggle or a skip reason string.
type Skip struct {
	set    bool
	boolV  bool
	reason string
}

// SkipBool creates a boolean skip value.
func SkipBool(v bool) Skip { return Skip{set: true, boolV: v} }

// SkipReason creates a reason-string skip value (or boolean true if empty).
func SkipReason(reason string) Skip {
	if reason == "" {
		return SkipBool(true)
	}
	return Skip{set: true, reason: reason}
}

// IsZero reports whether Skip is unset.
func (s Skip) IsZero() bool { return !s.set }

func (s Skip) toAny() any {
	if !s.set {
		return nil
	}
	if s.reason != "" {
		return s.reason
	}
	return s.boolV
}

// MarshalYAML emits a boolean or skip reason string.
func (s Skip) MarshalYAML() (any, error) { return s.toAny(), nil }

// MarshalJSON emits a boolean or skip reason string.
func (s Skip) MarshalJSON() ([]byte, error) { return json.Marshal(s.toAny()) }

// ExitStatus matches either a specific exit code or "*" for any exit code.
type ExitStatus struct {
	set  bool
	any  bool
	code int
}

// ExitCode matches a specific process exit status.
func ExitCode(code int) ExitStatus { return ExitStatus{set: true, code: code} }

// ExitAny matches any non-zero exit status ("*").
func ExitAny() ExitStatus { return ExitStatus{set: true, any: true} }

// IsZero reports whether ExitStatus is unset.
func (e ExitStatus) IsZero() bool { return !e.set }

// MarshalYAML emits an integer or "*".
func (e ExitStatus) MarshalYAML() (any, error) {
	if !e.set {
		return nil, nil
	}
	if e.any {
		return "*", nil
	}
	return e.code, nil
}

// MarshalJSON emits an integer or "*".
func (e ExitStatus) MarshalJSON() ([]byte, error) {
	v, err := e.MarshalYAML()
	if err != nil {
		return nil, err
	}
	return json.Marshal(v)
}

// AutoRetry configures an automatic retry rule on an action.
type AutoRetry struct {
	Limit      int        `yaml:"limit,omitempty" json:"limit,omitempty"`
	ExitStatus ExitStatus `yaml:"exit_status,omitempty" json:"exit_status,omitzero"`
}

// RetryConfig configures action retry behavior.
type RetryConfig struct {
	Automatic []AutoRetry `yaml:"automatic,omitempty" json:"automatic,omitempty"`
}

// SoftFailEntry matches an exit status that should be treated as a soft failure.
type SoftFailEntry struct {
	ExitStatus ExitStatus `yaml:"exit_status" json:"exit_status"`
}

// SoftFail configures soft failure as either a boolean or exit-code rules.
type SoftFail struct {
	set     bool
	enabled bool
	entries []SoftFailEntry
}

// SoftFailBool sets boolean soft_fail.
func SoftFailBool(v bool) SoftFail { return SoftFail{set: true, enabled: v} }

// SoftFailCodes sets exit-code-specific soft_fail rules.
func SoftFailCodes(codes ...ExitStatus) SoftFail {
	entries := make([]SoftFailEntry, 0, len(codes))
	for _, c := range codes {
		entries = append(entries, SoftFailEntry{ExitStatus: c})
	}
	return SoftFail{set: true, entries: entries}
}

// IsZero reports whether SoftFail is unset.
func (s SoftFail) IsZero() bool { return !s.set }

func (s SoftFail) toAny() any {
	if !s.set {
		return nil
	}
	if len(s.entries) > 0 {
		return s.entries
	}
	return s.enabled
}

// MarshalYAML emits bool or list of exit_status entries.
func (s SoftFail) MarshalYAML() (any, error) { return s.toAny(), nil }

// MarshalJSON emits bool or list of exit_status entries.
func (s SoftFail) MarshalJSON() ([]byte, error) { return json.Marshal(s.toAny()) }

// MatrixAdjustment customizes or skips a specific matrix combination.
type MatrixAdjustment struct {
	With     map[string]any `yaml:"with" json:"with"`
	Skip     Skip           `yaml:"skip,omitempty" json:"skip,omitzero"`
	SoftFail SoftFail       `yaml:"soft_fail,omitempty" json:"soft_fail,omitzero"`
}

// MatrixConfig defines a build/test matrix.
type MatrixConfig struct {
	Setup       map[string][]any   `yaml:"setup" json:"setup"`
	Adjustments []MatrixAdjustment `yaml:"adjustments,omitempty" json:"adjustments,omitempty"`
}

// StorageRef references a named storage backend (either shorthand name or full spec).
type StorageRef struct {
	Store   string   `yaml:"store" json:"store"`
	From    string   `yaml:"from,omitempty" json:"from,omitempty"`
	To      string   `yaml:"to,omitempty" json:"to,omitempty"`
	Paths   []string `yaml:"paths,omitempty" json:"paths,omitempty"`
	Exclude []string `yaml:"exclude,omitempty" json:"exclude,omitempty"`
}

// StoreName creates a shorthand storage reference by name.
func StoreName(name string) StorageRef { return StorageRef{Store: name} }

// MarshalYAML emits a string if only Store is set, or an object otherwise.
func (s StorageRef) MarshalYAML() (any, error) {
	if s.From == "" && s.To == "" && len(s.Paths) == 0 && len(s.Exclude) == 0 {
		return s.Store, nil
	}
	type plain StorageRef
	return plain(s), nil
}

// MarshalJSON matches the YAML encoding.
func (s StorageRef) MarshalJSON() ([]byte, error) {
	v, err := s.MarshalYAML()
	if err != nil {
		return nil, err
	}
	return json.Marshal(v)
}

// DeployMode is the execution mode for Helm, Terraform, and Kustomize actions.
type DeployMode string

const (
	DeployApply   DeployMode = "apply"
	DeployPlan    DeployMode = "plan"
	DeployDestroy DeployMode = "destroy"
)

// DeployApproval configures an approval gate on deploy actions.
type DeployApproval struct {
	set       bool
	enabled   bool
	hasPrompt bool
	prompt    string
}

// ApproveBool creates a boolean deploy approval configuration.
func ApproveBool(v bool) DeployApproval {
	return DeployApproval{set: true, enabled: v}
}

// ApprovePrompt creates an approval gate with a custom operator prompt.
func ApprovePrompt(prompt string) DeployApproval {
	return DeployApproval{set: true, enabled: true, hasPrompt: true, prompt: prompt}
}

// IsZero reports whether DeployApproval is unset.
func (a DeployApproval) IsZero() bool { return !a.set }

// IsEnabled reports whether approval is actively enabled.
func (a DeployApproval) IsEnabled() bool { return a.set && (a.enabled || a.hasPrompt) }

func (a DeployApproval) toAny() any {
	if !a.set {
		return nil
	}
	if a.hasPrompt {
		return map[string]any{"prompt": a.prompt}
	}
	return a.enabled
}

// MarshalYAML encodes DeployApproval as bool or {prompt: ...}.
func (a DeployApproval) MarshalYAML() (any, error) { return a.toAny(), nil }

// MarshalJSON encodes DeployApproval as bool or {"prompt": ...}.
func (a DeployApproval) MarshalJSON() ([]byte, error) { return json.Marshal(a.toAny()) }

// RegistryAuth configures container or OCI chart registry credentials.
type RegistryAuth struct {
	Server   string `yaml:"server,omitempty" json:"server,omitempty"`
	Username string `yaml:"username,omitempty" json:"username,omitempty"`
	Password string `yaml:"password,omitempty" json:"password,omitempty"`
}

// KubernetesAuth configures target Kubernetes cluster authentication.
type KubernetesAuth struct {
	KubeconfigSecret string `yaml:"kubeconfig_secret,omitempty" json:"kubeconfig_secret,omitempty"`
	Context          string `yaml:"context,omitempty" json:"context,omitempty"`
	Server           string `yaml:"server,omitempty" json:"server,omitempty"`
	TokenSecret      string `yaml:"token_secret,omitempty" json:"token_secret,omitempty"`
	CASecret         string `yaml:"ca_secret,omitempty" json:"ca_secret,omitempty"`
	ClientCertSecret string `yaml:"client_cert_secret,omitempty" json:"client_cert_secret,omitempty"`
	ClientKeySecret  string `yaml:"client_key_secret,omitempty" json:"client_key_secret,omitempty"`
}
