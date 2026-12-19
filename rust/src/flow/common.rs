//! Shared action value types: string/list, dependency refs, skip/soft-fail,
//! retries, matrix configuration, registry auth, and Kubernetes auth.

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};
use serde_json::Value;

/// Either a single string or a list of strings (used for `command`, `branches`, etc.).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum StringOrList {
    One(String),
    Many(Vec<String>),
}

impl From<&str> for StringOrList {
    fn from(s: &str) -> Self {
        Self::One(s.to_owned())
    }
}

impl From<String> for StringOrList {
    fn from(s: String) -> Self {
        Self::One(s)
    }
}

impl From<Vec<String>> for StringOrList {
    fn from(v: Vec<String>) -> Self {
        Self::Many(v)
    }
}

/// Dependency reference in `depends_on:`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum DependencyRef {
    Key(String),
    Detailed {
        action: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        allow_failure: Option<bool>,
    },
}

impl DependencyRef {
    /// Returns the referenced action key.
    pub fn action_key(&self) -> &str {
        match self {
            Self::Key(k) | Self::Detailed { action: k, .. } => k.as_str(),
        }
    }

    /// Creates a dependency that permits the upstream action to fail.
    pub fn allow_failure(action: impl Into<String>) -> Self {
        Self::Detailed {
            action: action.into(),
            allow_failure: Some(true),
        }
    }
}

impl From<&str> for DependencyRef {
    fn from(s: &str) -> Self {
        Self::Key(s.to_owned())
    }
}

impl From<String> for DependencyRef {
    fn from(s: String) -> Self {
        Self::Key(s)
    }
}

impl From<&String> for DependencyRef {
    fn from(s: &String) -> Self {
        Self::Key(s.clone())
    }
}

/// Skip setting (`skip: true` or `skip: "reason"`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Skip {
    Bool(bool),
    Reason(String),
}

impl From<bool> for Skip {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<&str> for Skip {
    fn from(s: &str) -> Self {
        Self::Reason(s.to_owned())
    }
}

impl From<String> for Skip {
    fn from(s: String) -> Self {
        Self::Reason(s)
    }
}

/// Exit status matcher for automatic retries and soft-fail entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitStatusMatch {
    Code(i32),
    Any,
}

impl Serialize for ExitStatusMatch {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Code(c) => serializer.serialize_i32(*c),
            Self::Any => serializer.serialize_str("*"),
        }
    }
}

/// Soft-fail configuration (`soft_fail: true` or list of exit statuses).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum SoftFail {
    Bool(bool),
    ExitStatuses(Vec<SoftFailEntry>),
}

impl From<bool> for SoftFail {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SoftFailEntry {
    pub exit_status: ExitStatusMatch,
}

impl SoftFailEntry {
    pub fn new(exit_status: ExitStatusMatch) -> Self {
        Self { exit_status }
    }
}

/// Automatic retry rule inside [`RetryConfig`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AutoRetry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_status: Option<ExitStatusMatch>,
}

impl AutoRetry {
    pub fn new(limit: u32, exit_status: Option<ExitStatusMatch>) -> Self {
        Self {
            limit: Some(limit),
            exit_status,
        }
    }
}

/// Action retry configuration (`retry:`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RetryConfig {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub automatic: Vec<AutoRetry>,
}

impl RetryConfig {
    pub fn automatic(rules: Vec<AutoRetry>) -> Self {
        Self { automatic: rules }
    }
}

/// Matrix adjustment entry overriding `skip` or `soft_fail` for a matching combination.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MatrixAdjustment {
    pub with: BTreeMap<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<Skip>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soft_fail: Option<SoftFail>,
}

/// Matrix fan-out configuration (`matrix:`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MatrixConfig {
    pub setup: BTreeMap<String, Vec<Value>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub adjustments: Vec<MatrixAdjustment>,
}

impl MatrixConfig {
    pub fn new(setup: BTreeMap<String, Vec<Value>>) -> Self {
        Self {
            setup,
            adjustments: Vec::new(),
        }
    }

    pub fn adjustment(mut self, adj: MatrixAdjustment) -> Self {
        self.adjustments.push(adj);
        self
    }
}

/// Container / OCI registry authentication (`registry:`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RegistryAuth {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

impl RegistryAuth {
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            server: None,
            username: Some(username.into()),
            password: Some(password.into()),
        }
    }

    pub fn server(mut self, server: impl Into<String>) -> Self {
        self.server = Some(server.into());
        self
    }
}

/// Kubernetes cluster authentication block (`kubernetes:`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct KubernetesAuth {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kubeconfig_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ca_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_cert_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_key_secret: Option<String>,
}
