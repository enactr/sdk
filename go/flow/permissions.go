package flow

import (
	"encoding/json"
	"fmt"
	"sort"
)

// PermissionLevel is the access level granted to a repository permission scope.
type PermissionLevel string

const (
	PermissionRead  PermissionLevel = "read"
	PermissionWrite PermissionLevel = "write"
	PermissionNone  PermissionLevel = "none"
)

// Permissions configures repository credential permissions (`permissions:`) on
// a Flow or task action: `"read-all"`, `"write-all"`, `{}` (disabled), or a
// per-scope map.
type Permissions struct {
	shorthand string
	scopes    map[string]PermissionLevel
}

// PermissionsReadAll requests read access across all repository scopes granted
// to the GitHub App installation.
func PermissionsReadAll() Permissions {
	return Permissions{shorthand: "read-all"}
}

// PermissionsWriteAll requests read/write access (capped at write) across all
// repository scopes granted to the GitHub App installation.
func PermissionsWriteAll() Permissions {
	return Permissions{shorthand: "write-all"}
}

// PermissionsNone emits `permissions: {}` to disable repository credentials.
func PermissionsNone() Permissions {
	return Permissions{scopes: map[string]PermissionLevel{}}
}

// PermissionsScopes requests explicit per-scope repository permissions.
func PermissionsScopes(scopes map[string]PermissionLevel) Permissions {
	cp := make(map[string]PermissionLevel, len(scopes))
	for k, v := range scopes {
		cp[k] = v
	}
	return Permissions{scopes: cp}
}

func (p Permissions) MarshalYAML() (any, error) {
	if p.shorthand != "" {
		return p.shorthand, nil
	}
	if p.scopes == nil {
		return map[string]PermissionLevel{}, nil
	}
	return p.scopes, nil
}

func (p Permissions) MarshalJSON() ([]byte, error) {
	if p.shorthand != "" {
		return json.Marshal(p.shorthand)
	}
	if p.scopes == nil {
		return json.Marshal(map[string]PermissionLevel{})
	}
	return json.Marshal(p.scopes)
}

func normalizePermissionScope(raw string) (string, error) {
	switch raw {
	case "id-token", "id_token":
		return "", fmt.Errorf(`"id-token" is not a supported GitHub App installation permission`)
	case "actions", "checks", "contents", "deployments", "discussions",
		"environments", "issues", "metadata", "packages", "pages", "statuses":
		return raw, nil
	case "pull-requests", "pull_requests":
		return "pull_requests", nil
	case "security-events", "security_events":
		return "security_events", nil
	default:
		return "", fmt.Errorf("unknown permission scope %q", raw)
	}
}

func validatePermissions(scope string, p *Permissions, issues *[]string) {
	if p == nil {
		return
	}
	if p.shorthand != "" {
		if p.shorthand != "read-all" && p.shorthand != "write-all" {
			*issues = append(*issues, fmt.Sprintf("%s.permissions: invalid shorthand %q (expected \"read-all\" or \"write-all\")", scope, p.shorthand))
		}
		if len(p.scopes) > 0 {
			*issues = append(*issues, fmt.Sprintf("%s.permissions: shorthand and scope map are mutually exclusive", scope))
		}
		return
	}
	keys := make([]string, 0, len(p.scopes))
	for k := range p.scopes {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	seen := make(map[string]struct{}, len(keys))
	for _, k := range keys {
		canonical, err := normalizePermissionScope(k)
		if err != nil {
			*issues = append(*issues, fmt.Sprintf("%s.permissions: %v", scope, err))
			continue
		}
		if _, dup := seen[canonical]; dup {
			*issues = append(*issues, fmt.Sprintf("%s.permissions: duplicate permission scope %q", scope, canonical))
		}
		seen[canonical] = struct{}{}
		lvl := p.scopes[k]
		if lvl != PermissionRead && lvl != PermissionWrite && lvl != PermissionNone {
			*issues = append(*issues, fmt.Sprintf("%s.permissions.%s: invalid level %q (expected \"read\", \"write\", or \"none\")", scope, k, lvl))
		}
	}
}
