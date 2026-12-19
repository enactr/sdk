//! In-pod [`ActionContext`] for scripts running inside an Enactr action pod.
//!
//! Uses `ENACTR_ACTION_TOKEN` directly as a Bearer ES256 JWT with zero
//! `POST /auth/token` exchanges, calling `enactr.runtime.v1.ActionContextService`
//! plus `WorkspaceOrAction` RPCs on `RunService` and `MetadataService`.

mod accessors;
mod env;

use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;

use connectrpc::ConnectError;
use connectrpc::client::{CallOptions, HttpClient};

use crate::client::run_types::{ActionInfo, Annotation, AnnotationStyle, UploadActionsResult};
use crate::client::types::{
    Metadata, validate_metadata_key, validate_metadata_value, validate_non_empty,
};
use crate::error::Error;
use crate::generated::connect::enactr::runtime::v1::ActionContextServiceClient;
use crate::generated::connect::enactr::v1::{MetadataServiceClient, RunServiceClient};
use crate::generated::proto::enactr::runtime::v1::{SetMetadataRequest, UploadActionsRequest};
use crate::generated::proto::enactr::v1::{
    CreateAnnotationRequest, GetMetaDataRequest, GetMetadataRequest, ListMetadataRequest,
    SetMetaDataRequest,
};
use crate::transport::{
    DEFAULT_RPC_TIMEOUT, MAX_RETRY_ATTEMPTS, SecretString, backoff_delay, bearer_options,
    build_connect_transport, retry_after_from_connect_error, validate_server_url,
};

pub use env::ActionEnv;

/// In-pod runtime context constructed from `ENACTR_*` environment variables.
#[derive(Clone)]
pub struct ActionContext {
    pub(super) server_url: String,
    pub(super) action_token: SecretString,
    pub(super) env: ActionEnv,
    timeout: Duration,
    action_context_rpc: ActionContextServiceClient<HttpClient>,
    run_rpc: RunServiceClient<HttpClient>,
    metadata_rpc: MetadataServiceClient<HttpClient>,
}

impl ActionContext {
    /// Reads `ENACTR_SERVER_URL`, `ENACTR_ACTION_TOKEN`, and `ENACTR_*` metadata
    /// environment variables injected by the Enactr runner.
    ///
    /// Fails immediately with [`Error::Config`] if `ENACTR_TOKEN` is also present.
    pub fn from_env() -> Result<Self, Error> {
        Self::from_env_lookup(|k| std::env::var(k).ok(), false)
    }

    /// Constructs an [`ActionContext`] from an explicit map or key/value iterable
    /// (enforcing HTTPS for non-loopback URLs).
    pub fn from_map<I, K, V>(vars: I) -> Result<Self, Error>
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        Self::from_map_with_options(vars, false)
    }

    /// Constructs an [`ActionContext`] from an explicit map or key/value iterable
    /// with configurable `allow_insecure_http`.
    pub fn from_map_with_options<I, K, V>(vars: I, allow_insecure_http: bool) -> Result<Self, Error>
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let map: HashMap<String, String> = vars
            .into_iter()
            .map(|(k, v)| (k.as_ref().to_owned(), v.as_ref().to_owned()))
            .collect();
        Self::from_env_lookup(|k| map.get(k).cloned(), allow_insecure_http)
    }

    /// Testable constructor reading environment variables from a custom lookup.
    #[doc(hidden)]
    pub fn from_env_lookup(
        lookup: impl Fn(&str) -> Option<String>,
        allow_insecure_http: bool,
    ) -> Result<Self, Error> {
        let non_empty = |k: &str| {
            lookup(k)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };

        let action_tok = non_empty("ENACTR_ACTION_TOKEN");
        let api_tok = non_empty("ENACTR_TOKEN");
        if action_tok.is_some() && api_tok.is_some() {
            return Err(Error::Config(
                "ENACTR_ACTION_TOKEN and ENACTR_TOKEN are both set; set only one \
                 (store workspace API tokens under a separate secret name such as OPS_API_TOKEN)"
                    .to_owned(),
            ));
        }

        let raw_url = non_empty("ENACTR_SERVER_URL")
            .or_else(|| non_empty("ENACTR_URL"))
            .ok_or_else(|| Error::Config("ENACTR_SERVER_URL is not set".to_owned()))?;
        let server_url = validate_server_url(&raw_url, allow_insecure_http)?;
        let token =
            action_tok.ok_or_else(|| Error::Config("ENACTR_ACTION_TOKEN is not set".to_owned()))?;

        let timeout = DEFAULT_RPC_TIMEOUT;
        let (http, base_cfg) = build_connect_transport(&server_url, timeout, allow_insecure_http)?;

        Ok(Self {
            server_url,
            action_token: SecretString::new(token),
            env: ActionEnv::from_lookup(&lookup)?,
            timeout,
            action_context_rpc: ActionContextServiceClient::new(http.clone(), base_cfg.clone()),
            run_rpc: RunServiceClient::new(http.clone(), base_cfg.clone()),
            metadata_rpc: MetadataServiceClient::new(http, base_cfg),
        })
    }

    /// Validates and dynamically splices `actions` into the current run via
    /// `enactr.runtime.v1.ActionContextService/UploadActions`.
    #[cfg(feature = "flow")]
    pub async fn upload_actions(
        &self,
        actions: &[crate::flow::Action],
    ) -> Result<UploadActionsResult, Error> {
        let yaml = crate::flow::actions_to_yaml(actions)?;
        self.upload_actions_yaml(&yaml).await
    }

    /// Uploads a raw `actions:` fragment YAML string via
    /// `enactr.runtime.v1.ActionContextService/UploadActions`.
    pub async fn upload_actions_yaml(
        &self,
        actions_yaml: &str,
    ) -> Result<UploadActionsResult, Error> {
        validate_non_empty("actions_yaml", actions_yaml)?;
        let req = UploadActionsRequest {
            run_id: self.env.run_id.clone(),
            action_id: self.env.action_id.clone(),
            actions_yaml: actions_yaml.to_owned(),
            ..Default::default()
        };
        let resp = self
            .action_context_rpc
            .upload_actions_with_options(req, self.call_options()?)
            .await
            .map_err(Error::from_connect_error)?
            .into_owned();
        Ok(UploadActionsResult {
            actions_created: resp.actions_created,
            inserted_actions: resp
                .inserted_actions
                .into_iter()
                .map(ActionInfo::from)
                .collect(),
        })
    }

    /// Sets an ephemeral metadata entry on the current run (`RunService/SetMetaData`).
    pub async fn set_run_metadata(&self, key: &str, value: &str) -> Result<(), Error> {
        validate_non_empty("key", key)?;
        let req = SetMetaDataRequest {
            run_id: self.env.run_id.clone(),
            key: key.to_owned(),
            value: value.to_owned(),
            ..Default::default()
        };
        let _ = self
            .run_rpc
            .set_meta_data_with_options(req, self.call_options()?)
            .await
            .map_err(Error::from_connect_error)?;
        Ok(())
    }

    /// Reads an ephemeral metadata entry from the current run (`RunService/GetMetaData`).
    pub async fn get_run_metadata(&self, key: &str) -> Result<String, Error> {
        validate_non_empty("key", key)?;
        let req = GetMetaDataRequest {
            run_id: self.env.run_id.clone(),
            key: key.to_owned(),
            ..Default::default()
        };
        let resp = self
            .call_read(|opts| self.run_rpc.get_meta_data_with_options(req.clone(), opts))
            .await?
            .into_owned();
        Ok(resp.value)
    }

    /// Persists a flow-scoped metadata entry on the current flow in the run's scope
    /// (`ActionContextService/SetMetadata`).
    pub async fn set_flow_metadata(&self, key: &str, value: &str) -> Result<Metadata, Error> {
        validate_metadata_key(key)?;
        validate_metadata_value(value)?;
        let req = SetMetadataRequest {
            key: key.to_owned(),
            value: value.to_owned(),
            ..Default::default()
        };
        let resp = self
            .action_context_rpc
            .set_metadata_with_options(req, self.call_options()?)
            .await
            .map_err(Error::from_connect_error)?
            .into_owned();
        resp.metadata
            .into_option()
            .map(Metadata::from)
            .ok_or_else(|| Error::NotFound(format!("SetMetadata returned no metadata for {key:?}")))
    }

    /// Reads a flow metadata key (`flow_ref = ""` reads own flow; `scope = None` reads run scope).
    pub async fn get_flow_metadata(
        &self,
        flow_ref: &str,
        key: &str,
        scope: Option<&str>,
    ) -> Result<Metadata, Error> {
        validate_metadata_key(key)?;
        let req = GetMetadataRequest {
            flow_ref: flow_ref.to_owned(),
            key: key.to_owned(),
            scope: scope.map(str::to_owned),
            ..Default::default()
        };
        let resp = self
            .call_read(|opts| {
                self.metadata_rpc
                    .get_metadata_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.metadata
            .into_option()
            .map(Metadata::from)
            .ok_or_else(|| Error::NotFound(format!("metadata key {key:?} not found")))
    }

    /// Lists flow metadata entries (`flow_ref = ""` lists own flow; `scope = None` reads run scope).
    pub async fn list_flow_metadata(
        &self,
        flow_ref: &str,
        scope: Option<&str>,
    ) -> Result<Vec<Metadata>, Error> {
        let req = ListMetadataRequest {
            flow_ref: flow_ref.to_owned(),
            scope: scope.map(str::to_owned),
            ..Default::default()
        };
        let resp = self
            .call_read(|opts| {
                self.metadata_rpc
                    .list_metadata_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(resp.metadata.into_iter().map(Metadata::from).collect())
    }

    /// Publishes an action-scoped Markdown annotation on the current run (`RunService/CreateAnnotation`).
    pub async fn annotate(
        &self,
        style: AnnotationStyle,
        body: impl Into<String>,
    ) -> Result<Annotation, Error> {
        self.create_annotation(true, style, body).await
    }

    /// Publishes a run-level Markdown annotation (empty `action_id`).
    pub async fn annotate_run(
        &self,
        style: AnnotationStyle,
        body: impl Into<String>,
    ) -> Result<Annotation, Error> {
        self.create_annotation(false, style, body).await
    }

    async fn create_annotation(
        &self,
        attach_action: bool,
        style: AnnotationStyle,
        body: impl Into<String>,
    ) -> Result<Annotation, Error> {
        let action_id = if attach_action {
            self.env.action_id.clone()
        } else {
            String::new()
        };
        let body_str = body.into();
        let req = CreateAnnotationRequest {
            run_id: self.env.run_id.clone(),
            action_id: action_id.clone(),
            style: style.as_str().to_owned(),
            body: body_str.clone(),
            ..Default::default()
        };
        let resp = self
            .run_rpc
            .create_annotation_with_options(req, self.call_options()?)
            .await
            .map_err(Error::from_connect_error)?
            .into_owned();
        Ok(resp
            .annotation
            .into_option()
            .map(Annotation::from)
            .unwrap_or_else(|| {
                Annotation::fallback(self.env.run_id.clone(), action_id, style, body_str)
            }))
    }

    fn call_options(&self) -> Result<CallOptions, Error> {
        bearer_options(&self.action_token, None)
    }

    async fn call_read<T, F, Fut>(&self, mut f: F) -> Result<T, Error>
    where
        F: FnMut(CallOptions) -> Fut,
        Fut: Future<Output = Result<T, ConnectError>>,
    {
        for attempt in 0..MAX_RETRY_ATTEMPTS {
            let opts = self.call_options()?;
            match f(opts).await {
                Ok(val) => return Ok(val),
                Err(err)
                    if Error::is_retryable_connect(&err) && attempt + 1 < MAX_RETRY_ATTEMPTS =>
                {
                    let delay =
                        backoff_delay(attempt, retry_after_from_connect_error(&err), self.timeout);
                    tokio::time::sleep(delay).await;
                }
                Err(err) => return Err(Error::from_connect_error(err)),
            }
        }
        Err(Error::Unavailable("read RPC exhausted retries".to_owned()))
    }
}
