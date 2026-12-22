package flow

import "encoding/json"

// PermissionLevel is the access level granted to a repository permission scope.
type PermissionLevel string

const (
	PermissionRead  PermissionLevel = "read"
	PermissionWrite PermissionLevel = "write"
	PermissionNone  PermissionLevel = "none"
)

// Permissions configures repository credential permissions (`permissions:`) on
// a Flow or task action: `"read-all"`, `"write-all"`, `{}` (disabled), or a
// per-scope map. Semantic validation of scope names and installation grants is
// enforced server-side.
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
