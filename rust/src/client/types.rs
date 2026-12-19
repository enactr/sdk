//! Metadata, secret, and variable domain types plus client-side payload
//! validators.

use std::fmt;

use chrono::{DateTime, Utc};

use crate::error::Error;
use crate::generated::proto::enactr::v1 as pb;
use crate::transport::from_proto_ts;

/// Maximum metadata key length (`^[A-Za-z0-9][A-Za-z0-9._-]{0,254}$`).
pub const MAX_METADATA_KEY_LEN: usize = 255;
/// Maximum flow metadata value length in bytes (32 KiB).
pub const MAX_METADATA_VALUE_BYTES: usize = 32 * 1024;
/// Maximum secret or variable value length in bytes (64 KiB).
pub const MAX_SECRET_OR_VAR_VALUE_BYTES: usize = 64 * 1024;

/// Validates a flow metadata key against `^[A-Za-z0-9][A-Za-z0-9._-]{0,254}$`.
pub(crate) fn validate_metadata_key(key: &str) -> Result<(), Error> {
    let bytes = key.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= MAX_METADATA_KEY_LEN
        && bytes[0].is_ascii_alphanumeric()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'.' | b'_' | b'-'));
    if !valid {
        return Err(Error::InvalidArgument(format!(
            "invalid metadata key {key:?}: must match ^[A-Za-z0-9][A-Za-z0-9._-]{{0,254}}$"
        )));
    }
    Ok(())
}

/// Validates a flow metadata value (`<= 32 KiB`, no NUL bytes).
pub(crate) fn validate_metadata_value(value: &str) -> Result<(), Error> {
    if value.len() > MAX_METADATA_VALUE_BYTES {
        return Err(Error::InvalidArgument(format!(
            "metadata value length {} exceeds {MAX_METADATA_VALUE_BYTES} bytes",
            value.len()
        )));
    }
    if value.contains('\0') {
        return Err(Error::InvalidArgument(
            "metadata value must not contain NUL bytes".to_owned(),
        ));
    }
    Ok(())
}

/// Validates a workspace secret value (non-empty valid UTF-8, `<= 64 KiB`).
pub(crate) fn validate_secret_value(value: &[u8]) -> Result<(), Error> {
    if value.is_empty() {
        return Err(Error::InvalidArgument(
            "secret value must not be empty".to_owned(),
        ));
    }
    if value.len() > MAX_SECRET_OR_VAR_VALUE_BYTES {
        return Err(Error::InvalidArgument(format!(
            "secret value length {} exceeds {MAX_SECRET_OR_VAR_VALUE_BYTES} bytes",
            value.len()
        )));
    }
    if std::str::from_utf8(value).is_err() {
        return Err(Error::InvalidArgument(
            "secret value must be valid UTF-8".to_owned(),
        ));
    }
    Ok(())
}

/// Validates a workspace variable value (`<= 64 KiB`).
pub(crate) fn validate_variable_value(value: &str) -> Result<(), Error> {
    if value.len() > MAX_SECRET_OR_VAR_VALUE_BYTES {
        return Err(Error::InvalidArgument(format!(
            "variable value length {} exceeds {MAX_SECRET_OR_VAR_VALUE_BYTES} bytes",
            value.len()
        )));
    }
    Ok(())
}

/// Validates that a canonical flow reference (`github://...` or `enactr://...`) is non-empty.
pub(crate) fn validate_flow_ref(flow_ref: &str) -> Result<(), Error> {
    if flow_ref.trim().is_empty() {
        return Err(Error::InvalidArgument(
            "flow_ref must not be empty".to_owned(),
        ));
    }
    Ok(())
}

/// Validates that a positive 1-based run number was provided.
pub(crate) fn validate_run_number(run_number: i32) -> Result<(), Error> {
    if run_number <= 0 {
        return Err(Error::InvalidArgument(format!(
            "run_number must be >= 1, got {run_number}"
        )));
    }
    Ok(())
}

/// Validates that a required identifier parameter is non-empty.
pub(crate) fn validate_non_empty(field: &str, value: &str) -> Result<(), Error> {
    if value.trim().is_empty() {
        return Err(Error::InvalidArgument(format!("{field} must not be empty")));
    }
    Ok(())
}

/// Persistent per-flow metadata entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub flow_id: String,
    pub scope: String,
    pub key: String,
    pub value: String,
    pub run_id: String,
    pub action_id: String,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<pb::Metadata> for Metadata {
    fn from(m: pb::Metadata) -> Self {
        Self {
            flow_id: m.flow_id,
            scope: m.scope,
            key: m.key,
            value: m.value,
            run_id: m.run_id,
            action_id: m.action_id,
            created_at: from_proto_ts(&m.created_at),
            updated_at: from_proto_ts(&m.updated_at),
        }
    }
}

/// Write-only workspace secret metadata (never carries secret bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSecret {
    pub id: String,
    pub name: String,
    pub workspace_id: String,
    pub created_by: String,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<pb::WorkspaceSecret> for WorkspaceSecret {
    fn from(s: pb::WorkspaceSecret) -> Self {
        Self {
            id: s.id,
            name: s.name,
            workspace_id: s.workspace_id,
            created_by: s.created_by,
            created_at: from_proto_ts(&s.created_at),
            updated_at: from_proto_ts(&s.updated_at),
        }
    }
}

/// Secret audit log record returned by `secrets().stream_events()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretEvent {
    pub id: i64,
    pub event_type: String,
    pub secret_names: Vec<String>,
    pub actor_id: String,
    pub action_id: String,
    pub run_id: String,
    pub created_at: DateTime<Utc>,
    pub actor_display: String,
    pub flow_name: String,
    pub run_number: i32,
    pub action_label: String,
}

impl From<pb::WorkspaceSecretEvent> for SecretEvent {
    fn from(e: pb::WorkspaceSecretEvent) -> Self {
        Self {
            id: e.id,
            event_type: e.event_type,
            secret_names: e.secret_names,
            actor_id: e.actor_id,
            action_id: e.action_id,
            run_id: e.run_id,
            created_at: from_proto_ts(&e.created_at).unwrap_or(DateTime::<Utc>::UNIX_EPOCH),
            actor_display: e.actor_display,
            flow_name: e.flow_name,
            run_number: e.run_number,
            action_label: e.action_label,
        }
    }
}

/// Plaintext workspace variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceVariable {
    pub id: String,
    pub name: String,
    pub value: String,
    pub workspace_id: String,
    pub created_by: String,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<pb::WorkspaceVariable> for WorkspaceVariable {
    fn from(v: pb::WorkspaceVariable) -> Self {
        Self {
            id: v.id,
            name: v.name,
            value: v.value,
            workspace_id: v.workspace_id,
            created_by: v.created_by,
            created_at: from_proto_ts(&v.created_at),
            updated_at: from_proto_ts(&v.updated_at),
        }
    }
}

/// Visual style for run/action annotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationStyle {
    Info,
    Warning,
    Error,
    Success,
}

impl AnnotationStyle {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Success => "success",
        }
    }
}

impl fmt::Display for AnnotationStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Run or action annotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    pub id: String,
    pub run_id: String,
    pub action_id: String,
    pub style: String,
    pub body: String,
    pub created_at: Option<DateTime<Utc>>,
}

impl Annotation {
    pub(crate) fn fallback(
        run_id: String,
        action_id: String,
        style: AnnotationStyle,
        body: String,
    ) -> Self {
        Self {
            id: String::new(),
            run_id,
            action_id,
            style: style.as_str().to_owned(),
            body,
            created_at: None,
        }
    }
}

impl From<pb::Annotation> for Annotation {
    fn from(a: pb::Annotation) -> Self {
        Self {
            id: a.id,
            run_id: a.run_id,
            action_id: a.action_id,
            style: a.style,
            body: a.body,
            created_at: from_proto_ts(&a.created_at),
        }
    }
}
