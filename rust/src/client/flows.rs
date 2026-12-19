//! Control-plane `FlowService` client (`client.flows()`).

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::Arc;

use futures::Stream;

use crate::error::Error;
use crate::generated::proto::enactr::v1::{
    DeleteFlowRequest, DisableFlowRequest, EnableFlowRequest, FlowHealth as PbFlowHealth,
    FlowSort as PbFlowSort, GetFlowRequest, GetFlowSourceRequest, ListFlowsRequest, PutFlowRequest,
};

use super::ClientInner;
use super::flow_types::{FlowInfo, FlowSource, FlowsPage, ListFlowsOptions, PutFlowResult};
use super::types::validate_flow_ref;

/// Trait converting either raw YAML (`&str`, `&String`, `String`) or a typed
/// [`crate::flow::Flow`] into validated flow YAML for `flows().put()`.
pub trait IntoFlowYaml {
    fn into_flow_yaml(self) -> Result<String, Error>;
}

impl IntoFlowYaml for &str {
    fn into_flow_yaml(self) -> Result<String, Error> {
        Ok(self.to_owned())
    }
}

impl IntoFlowYaml for &String {
    fn into_flow_yaml(self) -> Result<String, Error> {
        Ok(self.clone())
    }
}

impl IntoFlowYaml for String {
    fn into_flow_yaml(self) -> Result<String, Error> {
        Ok(self)
    }
}

#[cfg(feature = "flow")]
impl IntoFlowYaml for &crate::flow::Flow {
    fn into_flow_yaml(self) -> Result<String, Error> {
        self.to_yaml()
    }
}

#[cfg(feature = "flow")]
impl IntoFlowYaml for crate::flow::Flow {
    fn into_flow_yaml(self) -> Result<String, Error> {
        self.to_yaml()
    }
}

/// Client for `enactr.v1.FlowService`.
#[derive(Clone)]
pub struct FlowsClient {
    inner: Arc<ClientInner>,
    workspace: Option<String>,
}

impl FlowsClient {
    pub(crate) fn new(inner: Arc<ClientInner>, workspace: Option<String>) -> Self {
        Self { inner, workspace }
    }

    /// Fetches a flow by canonical reference (`github://...` or `enactr://...`).
    pub async fn get(&self, flow_ref: &str) -> Result<FlowInfo, Error> {
        validate_flow_ref(flow_ref)?;
        let req = GetFlowRequest {
            flow_ref: flow_ref.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner.flow.get_flow_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.flow
            .into_option()
            .map(FlowInfo::from)
            .ok_or_else(|| Error::NotFound(format!("flow {flow_ref:?} not returned")))
    }

    /// Lists a single page of flows.
    pub async fn list(&self, opts: ListFlowsOptions) -> Result<FlowsPage, Error> {
        let req = ListFlowsRequest {
            page_size: opts.page_size,
            page_token: opts.page_token,
            query: opts.query,
            health: opts
                .health
                .into_iter()
                .map(|h| PbFlowHealth::from(h).into())
                .collect(),
            idle_days: opts.idle_days,
            sort: PbFlowSort::from(opts.sort).into(),
            repository_ref: opts.repository_ref,
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |call_opts| {
                self.inner
                    .flow
                    .list_flows_with_options(req.clone(), call_opts)
            })
            .await?
            .into_owned();
        Ok(FlowsPage {
            flows: resp.flows.into_iter().map(FlowInfo::from).collect(),
            next_page_token: resp.next_page_token,
            total_count: resp.total_count,
        })
    }

    /// Lazily streams matching flows across all pages using `page_token` -> `next_page_token`.
    pub fn stream(
        &self,
        opts: ListFlowsOptions,
    ) -> Pin<Box<dyn Stream<Item = Result<FlowInfo, Error>> + Send + 'static>> {
        struct State {
            client: FlowsClient,
            opts: ListFlowsOptions,
            buffer: VecDeque<FlowInfo>,
            started: bool,
            done: bool,
        }

        let state = State {
            client: self.clone(),
            opts,
            buffer: VecDeque::new(),
            started: false,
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
                if st.started && st.opts.page_token.is_empty() {
                    return None;
                }
                st.started = true;
                match st.client.list(st.opts.clone()).await {
                    Ok(page) => {
                        if page.flows.is_empty() {
                            return None;
                        }
                        st.opts.page_token = page.next_page_token;
                        if st.opts.page_token.is_empty() {
                            st.done = true;
                        }
                        st.buffer = page.flows.into();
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

    /// Creates or updates an `enactr://<path>` stored flow from a `&Flow` or raw YAML string.
    pub async fn put(
        &self,
        flow_ref: &str,
        content: impl IntoFlowYaml,
    ) -> Result<PutFlowResult, Error> {
        validate_flow_ref(flow_ref)?;
        let yaml = content.into_flow_yaml()?;
        let req = PutFlowRequest {
            flow_ref: flow_ref.to_owned(),
            content: yaml,
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.flow.put_flow_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        let flow =
            resp.flow.into_option().map(FlowInfo::from).ok_or_else(|| {
                Error::NotFound(format!("PutFlow returned no flow for {flow_ref:?}"))
            })?;
        Ok(PutFlowResult {
            flow,
            sha: resp.sha,
        })
    }

    /// Reads the raw YAML definition and content SHA of a flow.
    pub async fn get_source(&self, flow_ref: &str) -> Result<FlowSource, Error> {
        validate_flow_ref(flow_ref)?;
        let req = GetFlowSourceRequest {
            flow_ref: flow_ref.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner
                    .flow
                    .get_flow_source_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(FlowSource {
            content: resp.content,
            sha: resp.sha,
        })
    }

    /// Deletes an `enactr://<path>` stored flow.
    pub async fn delete(&self, flow_ref: &str) -> Result<(), Error> {
        validate_flow_ref(flow_ref)?;
        let req = DeleteFlowRequest {
            flow_ref: flow_ref.to_owned(),
            ..Default::default()
        };
        let _ = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.flow.delete_flow_with_options(req.clone(), opts)
            })
            .await?;
        Ok(())
    }

    /// Disables a flow with an optional human-readable reason.
    pub async fn disable(&self, flow_ref: &str, reason: &str) -> Result<FlowInfo, Error> {
        validate_flow_ref(flow_ref)?;
        let req = DisableFlowRequest {
            flow_ref: flow_ref.to_owned(),
            reason: reason.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.flow.disable_flow_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.flow.into_option().map(FlowInfo::from).ok_or_else(|| {
            Error::NotFound(format!("DisableFlow returned no flow for {flow_ref:?}"))
        })
    }

    /// Re-enables a manually disabled flow.
    pub async fn enable(&self, flow_ref: &str) -> Result<FlowInfo, Error> {
        validate_flow_ref(flow_ref)?;
        let req = EnableFlowRequest {
            flow_ref: flow_ref.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.flow.enable_flow_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.flow
            .into_option()
            .map(FlowInfo::from)
            .ok_or_else(|| Error::NotFound(format!("EnableFlow returned no flow for {flow_ref:?}")))
    }
}
