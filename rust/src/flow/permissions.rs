//! Typed `permissions:` declarations for Enactr flows and task actions.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Serialize, Serializer};

use crate::error::Error;

/// Access level granted to a single repository permission scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionLevel {
    Read,
    Write,
    None,
}

/// Repository credential permissions (`permissions:`) on a [`Flow`](super::Flow)
/// or pod-executing task action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Permissions {
    /// Request read access across all repository scopes granted to the installation.
    ReadAll,
    /// Request read/write access (capped at `write`) across all repository scopes.
    WriteAll,
    /// Explicit per-scope access levels (an empty map emits `permissions: {}` to disable credentials).
    Scopes(BTreeMap<String, PermissionLevel>),
}

impl Permissions {
    pub fn read_all() -> Self {
        Self::ReadAll
    }

    pub fn write_all() -> Self {
        Self::WriteAll
    }

    /// Emits `permissions: {}` to explicitly disable repository credentials.
    pub fn none() -> Self {
        Self::Scopes(BTreeMap::new())
    }

    pub fn scopes(scopes: BTreeMap<String, PermissionLevel>) -> Self {
        Self::Scopes(scopes)
    }

    /// Inserts a scope into a `Scopes` permission block (converting from a
    /// shorthand if called on one).
    pub fn scope(mut self, scope: impl Into<String>, level: PermissionLevel) -> Self {
        match &mut self {
            Self::Scopes(map) => {
                map.insert(scope.into(), level);
                self
            }
            _ => {
                let mut map = BTreeMap::new();
                map.insert(scope.into(), level);
                Self::Scopes(map)
            }
        }
    }
}

impl Serialize for Permissions {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::ReadAll => serializer.serialize_str("read-all"),
            Self::WriteAll => serializer.serialize_str("write-all"),
            Self::Scopes(map) => map.serialize(serializer),
        }
    }
}

fn normalize_scope(raw: &str) -> Result<&'static str, String> {
    match raw {
        "id-token" | "id_token" => {
            Err("\"id-token\" is not a supported GitHub App installation permission".to_owned())
        }
        "actions" => Ok("actions"),
        "checks" => Ok("checks"),
        "contents" => Ok("contents"),
        "deployments" => Ok("deployments"),
        "discussions" => Ok("discussions"),
        "environments" => Ok("environments"),
        "issues" => Ok("issues"),
        "metadata" => Ok("metadata"),
        "packages" => Ok("packages"),
        "pages" => Ok("pages"),
        "pull-requests" | "pull_requests" => Ok("pull_requests"),
        "security-events" | "security_events" => Ok("security_events"),
        "statuses" => Ok("statuses"),
        other => Err(format!("unknown permission scope {other:?}")),
    }
}

pub(crate) fn validate_permissions(perms: Option<&Permissions>, loc: &str) -> Result<(), Error> {
    let Some(Permissions::Scopes(map)) = perms else {
        return Ok(());
    };
    let mut seen = BTreeSet::new();
    for key in map.keys() {
        let canonical = normalize_scope(key)
            .map_err(|e| Error::FlowValidation(format!("{loc}.permissions: {e}")))?;
        if !seen.insert(canonical) {
            return Err(Error::FlowValidation(format!(
                "{loc}.permissions: duplicate permission scope {canonical:?}"
            )));
        }
    }
    Ok(())
}
