//! Typed `permissions:` declarations for Enactr flows and task actions.
//!
//! Semantic validation of scope names and installation grants is enforced
//! server-side.

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};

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
