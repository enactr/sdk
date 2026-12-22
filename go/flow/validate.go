package flow

import (
	"fmt"
	"regexp"
	"strings"
)

var actionKeyPattern = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$`)

func validActionKey(key string) bool {
	return actionKeyPattern.MatchString(key)
}

func validateDeployMode(path, kind string, mode DeployMode, issues *[]string) {
	if mode != "" && mode != DeployApply && mode != DeployPlan && mode != DeployDestroy {
		*issues = append(*issues, fmt.Sprintf("%s: invalid %s mode %q", path, kind, mode))
	}
}

const (
	MaxActions         = 500
	MaxInputs          = 25
	MaxNotifyRules     = 10
	MaxNotifyTitle     = 256
	MaxNotifyMessage   = 4096
	MaxMetadataImports = 64
)

// ValidationError describes one or more offline structural violations in a Flow
// or dynamic action slice.
type ValidationError struct {
	Issues []string
}

func (e *ValidationError) Error() string {
	return "flow validation failed: " + strings.Join(e.Issues, "; ")
}

// Validate checks top-level flow limits and structural action invariants offline.
func (f *Flow) Validate() error {
	var issues []string
	if f == nil {
		return &ValidationError{Issues: []string{"flow is nil"}}
	}
	if len(f.Inputs) > MaxInputs {
		issues = append(issues, fmt.Sprintf("flow declares %d inputs (max %d)", len(f.Inputs), MaxInputs))
	}
	if len(f.Metadata) > MaxMetadataImports {
		issues = append(issues, fmt.Sprintf("flow declares %d metadata imports (max %d)", len(f.Metadata), MaxMetadataImports))
	}
	if f.Concurrency != nil && *f.Concurrency < 1 {
		issues = append(issues, "flow concurrency must be >= 1")
	}
	validateNotify("flow", f.Notify, &issues)
	validatePermissions("flow", f.Permissions, &issues)
	validateActionSlice(f.Actions, &issues)
	if len(issues) > 0 {
		return &ValidationError{Issues: issues}
	}
	return nil
}

// ValidateActions checks structural invariants on a standalone `actions:` slice
// (such as one passed to actionctx.Context.UploadActions).
func ValidateActions(actions []Action) error {
	var issues []string
	validateActionSlice(actions, &issues)
	if len(issues) > 0 {
		return &ValidationError{Issues: issues}
	}
	return nil
}

type flatAction struct {
	path   string
	action Action
}

func flattenActions(prefix string, actions []Action, out *[]flatAction, issues *[]string) {
	for i, a := range actions {
		p := fmt.Sprintf("%s[%d]", prefix, i)
		if a == nil {
			*issues = append(*issues, fmt.Sprintf("%s: action is nil", p))
			continue
		}
		if k := a.actionKey(); k != "" {
			p = fmt.Sprintf("%s(%s)", p, k)
		}
		*out = append(*out, flatAction{path: p, action: a})
		if g, ok := a.(*GroupBuilder); ok {
			flattenActions(p+".actions", g.actions, out, issues)
		}
	}
}

func validateActionSlice(actions []Action, issues *[]string) {
	if len(actions) == 0 {
		*issues = append(*issues, "actions must not be empty")
		return
	}

	var flat []flatAction
	flattenActions("actions", actions, &flat, issues)

	if len(flat) > MaxActions {
		*issues = append(*issues, fmt.Sprintf("flow contains %d actions (max %d)", len(flat), MaxActions))
	}

	declared := make(map[string]string, len(flat))
	for _, fa := range flat {
		fa.action.validateSelf(fa.path, issues)
		validateNotify(fa.path, fa.action.actionNotify(), issues)

		k := fa.action.actionKey()
		if k != "" {
			if !validActionKey(k) {
				*issues = append(*issues, fmt.Sprintf("%s: invalid action key %q (must match ^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$)", fa.path, k))
			}
			if prev, exists := declared[k]; exists {
				*issues = append(*issues, fmt.Sprintf("%s: duplicate action key %q (first declared at %s)", fa.path, k, prev))
			} else {
				declared[k] = fa.path
			}
		}
	}

	// Build adjacency graph for keyed actions and verify all depends_on targets exist.
	adj := make(map[string][]string, len(declared))
	inDegree := make(map[string]int, len(declared))
	for k := range declared {
		inDegree[k] = 0
	}

	for _, fa := range flat {
		src := fa.action.actionKey()
		for _, dep := range fa.action.actionDeps() {
			if dep.Action == "" {
				*issues = append(*issues, fmt.Sprintf("%s: depends_on contains empty key", fa.path))
				continue
			}
			if _, ok := declared[dep.Action]; !ok {
				*issues = append(*issues, fmt.Sprintf("%s: depends_on references unknown key %q", fa.path, dep.Action))
				continue
			}
			if src != "" {
				if dep.Action == src {
					*issues = append(*issues, fmt.Sprintf("%s: action %q cannot depend on itself", fa.path, src))
					continue
				}
				adj[dep.Action] = append(adj[dep.Action], src)
				inDegree[src]++
			}
		}
	}

	// Kahn's topological sort to detect DAG cycles.
	queue := make([]string, 0, len(inDegree))
	for k, deg := range inDegree {
		if deg == 0 {
			queue = append(queue, k)
		}
	}
	visited := 0
	for len(queue) > 0 {
		curr := queue[0]
		queue = queue[1:]
		visited++
		for _, next := range adj[curr] {
			inDegree[next]--
			if inDegree[next] == 0 {
				queue = append(queue, next)
			}
		}
	}
	if visited < len(declared) {
		*issues = append(*issues, "depends_on contains a dependency cycle")
	}
}

func validateNotify(scope string, rules []NotifyRule, issues *[]string) {
	if len(rules) > MaxNotifyRules {
		*issues = append(*issues, fmt.Sprintf("%s: notify has %d rules (max %d)", scope, len(rules), MaxNotifyRules))
	}
	for i, r := range rules {
		if r.Channel == "" {
			*issues = append(*issues, fmt.Sprintf("%s.notify[%d]: channel is required", scope, i))
		}
		if len(r.Title) > MaxNotifyTitle {
			*issues = append(*issues, fmt.Sprintf("%s.notify[%d]: title exceeds %d bytes", scope, i, MaxNotifyTitle))
		}
		if len(r.Message) > MaxNotifyMessage {
			*issues = append(*issues, fmt.Sprintf("%s.notify[%d]: message exceeds %d bytes", scope, i, MaxNotifyMessage))
		}
	}
}
