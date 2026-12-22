package flow

import (
	"fmt"
	"strings"
)

// Action is implemented by all 11 Enactr action builders.
type Action interface {
	actionKey() string
	actionDeps() []DependencyRef
	actionNotify() []NotifyRule
	validateSelf(path string, issues *[]string)
	toMap() map[string]any
}

// commonProps holds fields shared by all 11 action types.
type commonProps struct {
	key                    string
	label                  string
	ifExpr                 string
	dependsOn              []DependencyRef
	branches               []string
	skip                   Skip
	allowDependencyFailure *bool
	notify                 []NotifyRule
}

func (c *commonProps) applyToMap(m map[string]any) {
	if c.key != "" {
		m["key"] = c.key
	}
	if c.label != "" {
		m["label"] = c.label
	}
	if c.ifExpr != "" {
		m["if"] = c.ifExpr
	}
	if len(c.dependsOn) > 0 {
		m["depends_on"] = c.dependsOn
	}
	if len(c.branches) > 0 {
		m["branches"] = c.branches
	}
	if !c.skip.IsZero() {
		m["skip"] = c.skip.toAny()
	}
	if c.allowDependencyFailure != nil {
		m["allow_dependency_failure"] = *c.allowDependencyFailure
	}
	if len(c.notify) > 0 {
		m["notify"] = c.notify
	}
}

// taskProps holds fields shared by executable task actions (command, build, helm, terraform, kustomize, ai).
type taskProps struct {
	commonProps
	env              map[string]string
	agents           map[string]string
	resources        string
	timeout          Duration
	priority         *int
	matrix           *MatrixConfig
	retry            *RetryConfig
	softFail         SoftFail
	concurrency      *int
	concurrencyGroup string
	secrets          map[string]string
	variables        map[string]string
	checkout         *CheckoutConfig
	permissions      *Permissions
	pull             []StorageRef
}

func (t *taskProps) applyToMap(m map[string]any) {
	t.commonProps.applyToMap(m)
	if len(t.env) > 0 {
		m["env"] = t.env
	}
	if len(t.agents) > 0 {
		m["agents"] = t.agents
	}
	if t.resources != "" {
		m["resources"] = t.resources
	}
	if !t.timeout.IsZero() {
		m["timeout"] = t.timeout
	}
	if t.priority != nil {
		m["priority"] = *t.priority
	}
	if t.matrix != nil {
		m["matrix"] = t.matrix
	}
	if t.retry != nil {
		m["retry"] = t.retry
	}
	if !t.softFail.IsZero() {
		m["soft_fail"] = t.softFail
	}
	if t.concurrency != nil {
		m["concurrency"] = *t.concurrency
	}
	if t.concurrencyGroup != "" {
		m["concurrency_group"] = t.concurrencyGroup
	}
	if len(t.secrets) > 0 {
		m["secrets"] = t.secrets
	}
	if len(t.variables) > 0 {
		m["variables"] = t.variables
	}
	if t.checkout != nil {
		m["checkout"] = t.checkout
	}
	if t.permissions != nil {
		m["permissions"] = t.permissions
	}
	if len(t.pull) > 0 {
		m["pull"] = t.pull
	}
}

func (t *taskProps) validateTask(path string, issues *[]string) {
	if t.concurrency != nil {
		if *t.concurrency < 1 {
			*issues = append(*issues, fmt.Sprintf("%s: concurrency must be >= 1", path))
		} else if strings.TrimSpace(t.concurrencyGroup) == "" {
			*issues = append(*issues, fmt.Sprintf("%s: concurrency requires a non-empty concurrency_group", path))
		}
	}
	if len(t.concurrencyGroup) > 200 {
		*issues = append(*issues, fmt.Sprintf("%s: concurrency_group exceeds 200 bytes", path))
	}
	if t.timeout < 0 {
		*issues = append(*issues, fmt.Sprintf("%s: timeout must not be negative", path))
	}
	validatePermissions(path, t.permissions, issues)
}

func setStringMap(m *map[string]string, k, v string) {
	if *m == nil {
		*m = make(map[string]string)
	}
	(*m)[k] = v
}
