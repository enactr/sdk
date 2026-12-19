//! Control-plane API client (`EnactrClient`, `ClientBuilder`, service clients,
//! and optional `raw-proto` Layer 0 escape hatch).

mod flow_types;
mod flows;
mod metadata;
pub(crate) mod run_types;
mod runs;
mod secrets;
pub(crate) mod token;
pub(crate) mod types;
mod variables;
mod wait;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use connectrpc::client::{CallOptions, HttpClient};

use crate::error::Error;
use crate::generated::connect::enactr::v1::{
    FlowServiceClient, MetadataServiceClient, RunServiceClient, SecretServiceClient,
    VariableServiceClient,
};
use crate::transport::{
    DEFAULT_RPC_TIMEOUT, SecretString, bearer_options, build_connect_transport,
    build_exchange_http_client, validate_server_url,
};

pub use flow_types::{
    FlowHealth, FlowInfo, FlowSort, FlowSource, FlowsPage, ListFlowsOptions, PutFlowResult,
};
pub use flows::{FlowsClient, IntoFlowYaml};
pub use metadata::MetadataClient;
pub use run_types::{
    ActionGraph, ActionGraphEntry, ActionGraphEntryKind, ActionGraphFanoutKind, ActionInfo,
    Annotation, AnnotationStyle, CreateRunInput, DispatchInput, DispatchInputs, ListRunsOptions,
    RunInfo, RunSnapshot, RunsPage, UploadActionsResult,
};
pub use runs::RunsClient;
pub use secrets::{SecretBytes, SecretsClient};
pub use types::{Metadata, SecretEvent, WorkspaceSecret, WorkspaceVariable};
pub use variables::VariablesClient;
pub use wait::{OnBlockedActionCallback, OnUpdateCallback, WaitOptions};

use token::TokenManager;

pub(crate) struct ClientInner {
    pub(crate) server_url: String,
    pub(crate) tokens: TokenManager,
    pub(crate) flow: FlowServiceClient<HttpClient>,
    pub(crate) run: RunServiceClient<HttpClient>,
    pub(crate) metadata: MetadataServiceClient<HttpClient>,
    pub(crate) secret: SecretServiceClient<HttpClient>,
    pub(crate) variable: VariableServiceClient<HttpClient>,
}

/// Authenticated control-plane client for the 5 public `enactr.v1` unary services.
#[derive(Clone)]
pub struct EnactrClient {
    inner: Arc<ClientInner>,
    workspace: Option<String>,
}

impl fmt::Debug for EnactrClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnactrClient")
            .field("server_url", &self.inner.server_url)
            .field("workspace", &self.workspace)
            .field("tokens", &self.inner.tokens)
            .finish()
    }
}

impl EnactrClient {
    /// Constructs a client from environment variables:
    /// - `ENACTR_SERVER_URL` (required)
    /// - `ENACTR_TOKEN` (required; workspace API token)
    /// - `ENACTR_WORKSPACE` (optional safety guard header)
    ///
    /// Returns [`Error::Config`] immediately if `ENACTR_ACTION_TOKEN` is also set.
    pub async fn from_env() -> Result<Self, Error> {
        let env_var = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        Self::from_env_lookup(env_var).await
    }

    /// Testable helper reading configuration via a custom lookup closure.
    #[doc(hidden)]
    pub async fn from_env_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, Error> {
        let non_empty = |k: &str| {
            lookup(k)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let api_token = non_empty("ENACTR_TOKEN");
        let action_token = non_empty("ENACTR_ACTION_TOKEN");

        if api_token.is_some() && action_token.is_some() {
            return Err(Error::Config(
                "ENACTR_TOKEN and ENACTR_ACTION_TOKEN are both set; set only one \
                 (inside action pods, store API tokens under a separate secret name and pass via EnactrClient::builder)"
                    .to_owned(),
            ));
        }

        let server_url = non_empty("ENACTR_SERVER_URL")
            .or_else(|| non_empty("ENACTR_URL"))
            .ok_or_else(|| Error::Config("ENACTR_SERVER_URL is not set".to_owned()))?;
        let token = api_token.ok_or_else(|| Error::Config("ENACTR_TOKEN is not set".to_owned()))?;

        let mut builder = Self::builder(server_url).api_token(token);
        if let Some(ws) = non_empty("ENACTR_WORKSPACE") {
            builder = builder.workspace(ws);
        }
        builder.build().await
    }

    /// Starts building an [`EnactrClient`] targeting `server_url`.
    pub fn builder(server_url: impl Into<String>) -> ClientBuilder {
        ClientBuilder {
            server_url: server_url.into(),
            api_token: None,
            workspace: None,
            timeout: DEFAULT_RPC_TIMEOUT,
            allow_insecure_http: false,
        }
    }

    /// Returns the normalized server base URL (without trailing slash).
    pub fn server_url(&self) -> &str {
        &self.inner.server_url
    }

    /// Returns the configured `enactr-workspace` header guard, if any.
    pub fn workspace(&self) -> Option<&str> {
        self.workspace.as_deref()
    }

    /// Returns an immutable clone scoped to `workspace` (`enactr-workspace` header)
    /// while sharing the underlying HTTP pool and singleflight token cache.
    pub fn with_workspace(&self, slug: impl Into<String>) -> Self {
        let trimmed = slug.into().trim().to_owned();
        let workspace = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        Self {
            inner: Arc::clone(&self.inner),
            workspace,
        }
    }

    /// Returns the `FlowService` sub-client.
    pub fn flows(&self) -> FlowsClient {
        FlowsClient::new(Arc::clone(&self.inner), self.workspace.clone())
    }

    /// Returns the `RunService` sub-client.
    pub fn runs(&self) -> RunsClient {
        RunsClient::new(Arc::clone(&self.inner), self.workspace.clone())
    }

    /// Returns the `MetadataService` sub-client.
    pub fn metadata(&self) -> MetadataClient {
        MetadataClient::new(Arc::clone(&self.inner), self.workspace.clone())
    }

    /// Returns the `SecretService` sub-client.
    pub fn secrets(&self) -> SecretsClient {
        SecretsClient::new(Arc::clone(&self.inner), self.workspace.clone())
    }

    /// Returns the `VariableService` sub-client.
    pub fn variables(&self) -> VariablesClient {
        VariablesClient::new(Arc::clone(&self.inner), self.workspace.clone())
    }

    /// Obtains fresh ConnectRPC [`CallOptions`] carrying the current ES256
    /// `Authorization: Bearer` header and optional `enactr-workspace` header.
    pub async fn call_options(&self) -> Result<CallOptions, Error> {
        let (jwt, _) = self.inner.tokens.get_token().await?;
        bearer_options(&jwt, self.workspace.as_deref())
    }

    /// Returns Layer 0 unary ConnectRPC clients for direct protobuf access.
    #[cfg(feature = "raw-proto")]
    pub fn raw(&self) -> RawClient<'_> {
        RawClient { inner: &self.inner }
    }
}

/// Builder for [`EnactrClient`].
pub struct ClientBuilder {
    server_url: String,
    api_token: Option<SecretString>,
    workspace: Option<String>,
    timeout: Duration,
    allow_insecure_http: bool,
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("server_url", &self.server_url)
            .field("api_token", &self.api_token)
            .field("workspace", &self.workspace)
            .field("timeout", &self.timeout)
            .field("allow_insecure_http", &self.allow_insecure_http)
            .finish()
    }
}

impl ClientBuilder {
    /// Sets the raw workspace API token exchanged via `POST /auth/token`.
    pub fn api_token(mut self, token: impl Into<String>) -> Self {
        let trimmed = token.into().trim().to_owned();
        self.api_token = if trimmed.is_empty() {
            None
        } else {
            Some(SecretString::new(trimmed))
        };
        self
    }

    /// Sets the optional `enactr-workspace` fail-closed safety guard header.
    pub fn workspace(mut self, slug: impl Into<String>) -> Self {
        let trimmed = slug.into().trim().to_owned();
        self.workspace = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    /// Overrides the default 30s unary RPC timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Permits plaintext `http://` for non-loopback hosts.
    pub fn allow_insecure_http(mut self, allow: bool) -> Self {
        self.allow_insecure_http = allow;
        self
    }

    /// Validates configuration and constructs the [`EnactrClient`].
    pub async fn build(self) -> Result<EnactrClient, Error> {
        let server_url = validate_server_url(&self.server_url, self.allow_insecure_http)?;
        let raw_token = self
            .api_token
            .ok_or_else(|| Error::Config("api_token is required".to_owned()))?;

        let (http, base_cfg) =
            build_connect_transport(&server_url, self.timeout, self.allow_insecure_http)?;
        let exchange_http = build_exchange_http_client(self.timeout)?;
        let tokens = TokenManager::new(server_url.clone(), raw_token, exchange_http, self.timeout);

        Ok(EnactrClient {
            inner: Arc::new(ClientInner {
                server_url,
                tokens,
                flow: FlowServiceClient::new(http.clone(), base_cfg.clone()),
                run: RunServiceClient::new(http.clone(), base_cfg.clone()),
                metadata: MetadataServiceClient::new(http.clone(), base_cfg.clone()),
                secret: SecretServiceClient::new(http.clone(), base_cfg.clone()),
                variable: VariableServiceClient::new(http, base_cfg),
            }),
            workspace: self.workspace,
        })
    }
}

/// Layer 0 escape hatch providing direct access to the generated unary ConnectRPC
/// clients for the 5 public `enactr.v1` services.
#[cfg(feature = "raw-proto")]
pub struct RawClient<'a> {
    inner: &'a ClientInner,
}

#[cfg(feature = "raw-proto")]
impl<'a> RawClient<'a> {
    pub fn flow(&self) -> &'a FlowServiceClient<HttpClient> {
        &self.inner.flow
    }

    pub fn run(&self) -> &'a RunServiceClient<HttpClient> {
        &self.inner.run
    }

    pub fn metadata(&self) -> &'a MetadataServiceClient<HttpClient> {
        &self.inner.metadata
    }

    pub fn secret(&self) -> &'a SecretServiceClient<HttpClient> {
        &self.inner.secret
    }

    pub fn variable(&self) -> &'a VariableServiceClient<HttpClient> {
        &self.inner.variable
    }
}
