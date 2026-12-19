package flow

import "encoding/json"

// TriggerEvent configures branch, tag, path, type, or workflow filters for an event trigger.
type TriggerEvent struct {
	Branches       []string `yaml:"branches,omitempty" json:"branches,omitempty"`
	BranchesIgnore []string `yaml:"branches-ignore,omitempty" json:"branches-ignore,omitempty"`
	Paths          []string `yaml:"paths,omitempty" json:"paths,omitempty"`
	PathsIgnore    []string `yaml:"paths-ignore,omitempty" json:"paths-ignore,omitempty"`
	Tags           []string `yaml:"tags,omitempty" json:"tags,omitempty"`
	TagsIgnore     []string `yaml:"tags-ignore,omitempty" json:"tags-ignore,omitempty"`
	Types          []string `yaml:"types,omitempty" json:"types,omitempty"`
	Workflows      []string `yaml:"workflows,omitempty" json:"workflows,omitempty"`
}

// Event-specific trigger type aliases for ergonomic flow definitions.
type (
	PushTrigger               = TriggerEvent
	PullRequestTrigger        = TriggerEvent
	PullRequestTargetTrigger  = TriggerEvent
	ReleaseTrigger            = TriggerEvent
	MergeGroupTrigger         = TriggerEvent
	RepositoryDispatchTrigger = TriggerEvent
	WorkflowRunTrigger        = TriggerEvent
)

// ScheduleTrigger configures a cron schedule for a flow.
type ScheduleTrigger struct {
	Cron     string `yaml:"cron" json:"cron"`
	Timezone string `yaml:"timezone,omitempty" json:"timezone,omitempty"`
}

// Triggers configures the top-level `on:` trigger block of a flow.
type Triggers struct {
	Push               *TriggerEvent     `yaml:"push,omitempty" json:"push,omitempty"`
	PullRequest        *TriggerEvent     `yaml:"pull_request,omitempty" json:"pull_request,omitempty"`
	PullRequestTarget  *TriggerEvent     `yaml:"pull_request_target,omitempty" json:"pull_request_target,omitempty"`
	Schedule           []ScheduleTrigger `yaml:"schedule,omitempty" json:"schedule,omitempty"`
	Release            *TriggerEvent     `yaml:"release,omitempty" json:"release,omitempty"`
	MergeGroup         *TriggerEvent     `yaml:"merge_group,omitempty" json:"merge_group,omitempty"`
	RepositoryDispatch *TriggerEvent     `yaml:"repository_dispatch,omitempty" json:"repository_dispatch,omitempty"`
	WorkflowRun        *TriggerEvent     `yaml:"workflow_run,omitempty" json:"workflow_run,omitempty"`
}

// InputType is the declared type of a dispatch or input-gate field.
type InputType string

const (
	InputString  InputType = "string"
	InputBoolean InputType = "boolean"
	InputNumber  InputType = "number"
	InputChoice  InputType = "choice"
)

// InputSpec declares one dispatch input or operator input-gate field.
type InputSpec struct {
	Type        InputType `yaml:"type,omitempty" json:"type,omitempty"`
	Description string    `yaml:"description,omitempty" json:"description,omitempty"`
	Required    bool      `yaml:"required,omitempty" json:"required,omitempty"`
	Default     any       `yaml:"default,omitempty" json:"default,omitempty"`
	Options     []string  `yaml:"options,omitempty" json:"options,omitempty"`
}

// StorageScope controls artifact lifetime ("run" or "global").
type StorageScope string

const (
	ScopeRun    StorageScope = "run"
	ScopeGlobal StorageScope = "global"
)

// StorageAuth configures credentials for an HTTP artifact store.
type StorageAuth struct {
	TokenEnv    string `yaml:"token_env,omitempty" json:"token_env,omitempty"`
	UsernameEnv string `yaml:"username_env,omitempty" json:"username_env,omitempty"`
	PasswordEnv string `yaml:"password_env,omitempty" json:"password_env,omitempty"`
}

// S3Storage defines a named S3-compatible artifact backend.
type S3Storage struct {
	Name         string       `yaml:"name" json:"name"`
	Bucket       string       `yaml:"bucket" json:"bucket"`
	Endpoint     string       `yaml:"endpoint,omitempty" json:"endpoint,omitempty"`
	Region       string       `yaml:"region,omitempty" json:"region,omitempty"`
	Path         string       `yaml:"path,omitempty" json:"path,omitempty"`
	CreateBucket bool         `yaml:"create_bucket,omitempty" json:"create_bucket,omitempty"`
	Scope        StorageScope `yaml:"scope,omitempty" json:"scope,omitempty"`
}

// HTTPStorage defines a named HTTP artifact backend.
type HTTPStorage struct {
	Name  string       `yaml:"name" json:"name"`
	URL   string       `yaml:"url" json:"url"`
	Auth  *StorageAuth `yaml:"auth,omitempty" json:"auth,omitempty"`
	Scope StorageScope `yaml:"scope,omitempty" json:"scope,omitempty"`
}

// LocalStorage defines a named local-filesystem artifact backend.
type LocalStorage struct {
	Name  string       `yaml:"name" json:"name"`
	Path  string       `yaml:"path" json:"path"`
	Scope StorageScope `yaml:"scope,omitempty" json:"scope,omitempty"`
}

// StorageConfig configures named artifact backends for a flow.
type StorageConfig struct {
	S3    []S3Storage    `yaml:"s3,omitempty" json:"s3,omitempty"`
	HTTP  []HTTPStorage  `yaml:"http,omitempty" json:"http,omitempty"`
	Local []LocalStorage `yaml:"local,omitempty" json:"local,omitempty"`
}

// ResourceSpec defines Guaranteed QoS CPU and memory quantities.
type ResourceSpec struct {
	CPU    string `yaml:"cpu,omitempty" json:"cpu,omitempty"`
	Memory string `yaml:"memory,omitempty" json:"memory,omitempty"`
}

// MetadataImport imports persistent metadata from another flow into template variables.
type MetadataImport struct {
	Flow  string   `yaml:"flow" json:"flow"`
	Scope string   `yaml:"scope,omitempty" json:"scope,omitempty"`
	Keys  []string `yaml:"keys,omitempty" json:"keys,omitempty"`
}

// SlackRuleOptions customizes a Slack notification rule.
type SlackRuleOptions struct {
	Channel string `yaml:"channel,omitempty" json:"channel,omitempty"`
	Thread  bool   `yaml:"thread,omitempty" json:"thread,omitempty"`
}

// PagerDutyRuleOptions customizes a PagerDuty notification rule.
type PagerDutyRuleOptions struct {
	Severity  string `yaml:"severity,omitempty" json:"severity,omitempty"`
	Component string `yaml:"component,omitempty" json:"component,omitempty"`
	Group     string `yaml:"group,omitempty" json:"group,omitempty"`
	Class     string `yaml:"class,omitempty" json:"class,omitempty"`
	DedupKey  string `yaml:"dedup_key,omitempty" json:"dedup_key,omitempty"`
}

// NotifyRule defines a notification rule on a flow or action.
type NotifyRule struct {
	Channel   string                `yaml:"channel" json:"channel"`
	On        []string              `yaml:"on,omitempty" json:"on,omitempty"`
	If        string                `yaml:"if,omitempty" json:"if,omitempty"`
	Title     string                `yaml:"title,omitempty" json:"title,omitempty"`
	Message   string                `yaml:"message,omitempty" json:"message,omitempty"`
	Data      map[string]string     `yaml:"data,omitempty" json:"data,omitempty"`
	Slack     *SlackRuleOptions     `yaml:"slack,omitempty" json:"slack,omitempty"`
	PagerDuty *PagerDutyRuleOptions `yaml:"pagerduty,omitempty" json:"pagerduty,omitempty"`
}

// SubmodulesConfig represents checkout submodules as bool or "recursive".
type SubmodulesConfig struct {
	set       bool
	enabled   bool
	recursive bool
}

// SubmodulesBool sets submodules to true or false.
func SubmodulesBool(v bool) *SubmodulesConfig { return &SubmodulesConfig{set: true, enabled: v} }

// SubmodulesRecursive sets submodules to "recursive".
func SubmodulesRecursive() *SubmodulesConfig { return &SubmodulesConfig{set: true, recursive: true} }

// MarshalYAML encodes SubmodulesConfig as bool or "recursive".
func (s SubmodulesConfig) MarshalYAML() (any, error) {
	if !s.set {
		return nil, nil
	}
	if s.recursive {
		return "recursive", nil
	}
	return s.enabled, nil
}

// MarshalJSON encodes SubmodulesConfig as bool or "recursive".
func (s SubmodulesConfig) MarshalJSON() ([]byte, error) {
	v, err := s.MarshalYAML()
	if err != nil {
		return nil, err
	}
	return json.Marshal(v)
}

// CheckoutConfig configures Git checkout behavior for a flow or action.
type CheckoutConfig struct {
	Skip               bool              `yaml:"skip,omitempty" json:"skip,omitempty"`
	Depth              *int              `yaml:"depth,omitempty" json:"depth,omitempty"`
	Submodules         *SubmodulesConfig `yaml:"submodules,omitempty" json:"submodules,omitempty"`
	Sparse             []string          `yaml:"sparse,omitempty" json:"sparse,omitempty"`
	CommitVerification string            `yaml:"commit_verification,omitempty" json:"commit_verification,omitempty"`
}
