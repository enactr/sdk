package flow

import (
	"fmt"
	"strings"
)

// ValidationError describes one or more offline structural DAG violations in a
// Flow or dynamic action slice. Field-level validation and limits are enforced
// by the Enactr API on submission.
type ValidationError struct {
	Issues []string
}

func (e *ValidationError) Error() string {
	return "flow validation failed: " + strings.Join(e.Issues, "; ")
}

// Validate checks structural action graph invariants offline (non-empty
// actions, unique keys, valid depends_on targets, and acyclic DAG).
func (f *Flow) Validate() error {
	if f == nil {
		return &ValidationError{Issues: []string{"flow is nil"}}
	}
	return ValidateActions(f.Actions)
}

// ValidateActions checks structural DAG invariants on a standalone `actions:`
// slice (such as one passed to actionctx.Context.UploadActions).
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

	declared := make(map[string]string, len(flat))
	for _, fa := range flat {
		k := fa.action.actionKey()
		if k != "" {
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
			if strings.TrimSpace(dep.Action) == "" {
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
