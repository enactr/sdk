//! Control-plane `SecretService` client (`client.secrets()`) with lazy
//! descending `before_id` audit log streaming.

use std::collections::VecDeque;
use std::fmt;
use std::pin::Pin;
use std::sync::Arc;

use futures::Stream;

use crate::error::Error;
use crate::generated::proto::enactr::v1::{
    DeleteSecretRequest, ListSecretEventsRequest, ListSecretsRequest, PutSecretRequest,
};

use super::ClientInner;
use super::types::{SecretEvent, WorkspaceSecret, validate_non_empty, validate_secret_value};

const DEFAULT_EVENTS_PAGE_SIZE: i32 = 50;
const MAX_EVENTS_PAGE_SIZE: i32 = 200;

/// Redacted wrapper for secret value bytes so debug/log formatting never exposes
/// raw secret material.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretBytes(Vec<u8>);

impl SecretBytes {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    pub fn expose_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl From<&[u8]> for SecretBytes {
    fn from(b: &[u8]) -> Self {
        Self(b.to_vec())
    }
}

impl From<Vec<u8>> for SecretBytes {
    fn from(b: Vec<u8>) -> Self {
        Self(b)
    }
}

impl From<&str> for SecretBytes {
    fn from(s: &str) -> Self {
        Self(s.as_bytes().to_vec())
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl fmt::Display for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// Client for `enactr.v1.SecretService`.
#[derive(Clone)]
pub struct SecretsClient {
    inner: Arc<ClientInner>,
    workspace: Option<String>,
}

impl SecretsClient {
    pub(crate) fn new(inner: Arc<ClientInner>, workspace: Option<String>) -> Self {
        Self { inner, workspace }
    }

    /// Creates or replaces a write-only workspace secret (`<= 64 KiB` valid UTF-8).
    pub async fn put(&self, name: &str, value: &[u8]) -> Result<WorkspaceSecret, Error> {
        validate_non_empty("secret name", name)?;
        validate_secret_value(value)?;
        let secret = SecretBytes::from(value);
        let req = PutSecretRequest {
            name: name.to_owned(),
            value: secret.expose_bytes().to_vec(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.secret.put_secret_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.secret
            .into_option()
            .map(WorkspaceSecret::from)
            .ok_or_else(|| Error::NotFound(format!("PutSecret returned no metadata for {name:?}")))
    }

    /// Lists secret names and metadata (values are never returned).
    pub async fn list(&self) -> Result<Vec<WorkspaceSecret>, Error> {
        let req = ListSecretsRequest::default();
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner
                    .secret
                    .list_secrets_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(resp
            .secrets
            .into_iter()
            .map(WorkspaceSecret::from)
            .collect())
    }

    /// Deletes a named workspace secret.
    pub async fn delete(&self, name: &str) -> Result<(), Error> {
        validate_non_empty("secret name", name)?;
        let req = DeleteSecretRequest {
            name: name.to_owned(),
            ..Default::default()
        };
        let _ = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner
                    .secret
                    .delete_secret_with_options(req.clone(), opts)
            })
            .await?;
        Ok(())
    }

    /// Lazily streams secret audit events newest-first using descending `before_id`
    /// pagination (`page_size = 50`). Dropping or breaking from the stream
    /// immediately stops fetching further pages.
    pub fn stream_events(
        &self,
        secret_name: Option<&str>,
    ) -> Pin<Box<dyn Stream<Item = Result<SecretEvent, Error>> + Send + 'static>> {
        self.stream_events_with_page_size(secret_name, DEFAULT_EVENTS_PAGE_SIZE)
    }

    /// Lazily streams secret audit events newest-first with a custom `page_size`
    /// (clamped to `1..=200`).
    pub fn stream_events_with_page_size(
        &self,
        secret_name: Option<&str>,
        page_size: i32,
    ) -> Pin<Box<dyn Stream<Item = Result<SecretEvent, Error>> + Send + 'static>> {
        struct State {
            client: SecretsClient,
            name: String,
            limit: i32,
            before_id: i64,
            buffer: VecDeque<SecretEvent>,
            done: bool,
        }

        let state = State {
            client: self.clone(),
            name: secret_name.unwrap_or_default().to_owned(),
            limit: page_size.clamp(1, MAX_EVENTS_PAGE_SIZE),
            before_id: 0,
            buffer: VecDeque::new(),
            done: false,
        };

        Box::pin(futures::stream::unfold(state, |mut st| async move {
            loop {
                if let Some(item) = st.buffer.pop_front() {
                    return Some((Ok(item), st));
                }
                if st.done {
                    return None;
                }
                let req = ListSecretEventsRequest {
                    name: st.name.clone(),
                    limit: st.limit,
                    before_id: st.before_id,
                    ..Default::default()
                };
                match st
                    .client
                    .inner
                    .tokens
                    .call_read(st.client.workspace.as_deref(), |opts| {
                        st.client
                            .inner
                            .secret
                            .list_secret_events_with_options(req.clone(), opts)
                    })
                    .await
                {
                    Ok(resp) => {
                        let events: Vec<SecretEvent> = resp
                            .into_owned()
                            .events
                            .into_iter()
                            .map(SecretEvent::from)
                            .collect();
                        if events.is_empty() {
                            return None;
                        }
                        if (events.len() as i32) < st.limit {
                            st.done = true;
                        }
                        if let Some(last) = events.last() {
                            if last.id <= 0 || (st.before_id > 0 && last.id >= st.before_id) {
                                st.done = true;
                            } else {
                                st.before_id = last.id;
                            }
                        }
                        st.buffer = events.into();
                        if let Some(item) = st.buffer.pop_front() {
                            return Some((Ok(item), st));
                        }
                    }
                    Err(err) => {
                        st.done = true;
                        return Some((Err(err), st));
                    }
                }
            }
        }))
    }
}
