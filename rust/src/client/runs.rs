//! Control-plane `RunService` client (`client.runs()`) including adaptive `wait()`.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::Arc;

use futures::Stream;

use crate::error::Error;
use crate::generated::proto::enactr::v1::{
    ApproveRunRequest, CancelRunRequest, CreateAnnotationRequest, CreateRunRequest,
    GetDispatchInputsRequest, GetMetaDataRequest, GetRunRequest, ListRunsRequest, RetryRunRequest,
    SetMetaDataRequest, UnblockActionRequest,
};

use super::ClientInner;
use super::run_types::{
    ActionGraph, ActionInfo, Annotation, AnnotationStyle, CreateRunInput, DispatchInputs,
    ListRunsOptions, RunInfo, RunSnapshot, RunsPage, expect_run,
};
use super::types::{validate_flow_ref, validate_non_empty, validate_run_number};
use super::wait::{WaitOptions, stream_runs, wait_for_run};

/// Client for `enactr.v1.RunService`.
#[derive(Clone)]
pub struct RunsClient {
    inner: Arc<ClientInner>,
    workspace: Option<String>,
}

impl RunsClient {
    pub(crate) fn new(inner: Arc<ClientInner>, workspace: Option<String>) -> Self {
        Self { inner, workspace }
    }

    /// Dispatches a new run for a flow.
    pub async fn create(&self, input: CreateRunInput) -> Result<RunInfo, Error> {
        validate_flow_ref(&input.flow_ref)?;
        let req = CreateRunRequest {
            flow_ref: input.flow_ref,
            r#ref: input.git_ref.unwrap_or_default(),
            env: input.env.into_iter().collect(),
            meta_data: input.meta_data.into_iter().collect(),
            inputs: input.inputs.into_iter().collect(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.run.create_run_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        expect_run(resp.run, "CreateRun")
    }

    /// Reads the dispatch input schema declared by a flow at `git_ref` (empty = default branch).
    pub async fn get_dispatch_inputs(
        &self,
        flow_ref: &str,
        git_ref: &str,
    ) -> Result<DispatchInputs, Error> {
        validate_flow_ref(flow_ref)?;
        let req = GetDispatchInputsRequest {
            flow_ref: flow_ref.to_owned(),
            r#ref: git_ref.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner
                    .run
                    .get_dispatch_inputs_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(DispatchInputs {
            git_ref: resp.r#ref,
            ref_type: resp.ref_type,
            sha: resp.sha,
            inputs: resp.inputs.into_iter().map(Into::into).collect(),
        })
    }

    /// Fetches a full [`RunSnapshot`] (run state, action graph, annotations).
    pub async fn get(&self, flow_ref: &str, run_number: i32) -> Result<RunSnapshot, Error> {
        validate_flow_ref(flow_ref)?;
        validate_run_number(run_number)?;
        let req = GetRunRequest {
            flow_ref: flow_ref.to_owned(),
            run_number,
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner.run.get_run_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        let run = expect_run(resp.run, &format!("GetRun({flow_ref}#{run_number})"))?;
        let graph = resp
            .graph
            .into_option()
            .map(ActionGraph::from)
            .unwrap_or_default();
        Ok(RunSnapshot {
            run,
            graph,
            commit_url: resp.commit_url,
            head_commit_url: resp.head_commit_url,
            pull_request_url: resp.pull_request_url,
            superseded_action_ids: resp.superseded_action_ids.into_iter().collect(),
            annotations: resp.annotations.into_iter().map(Into::into).collect(),
        })
    }

    /// Lists a single page of runs.
    pub async fn list(&self, opts: ListRunsOptions) -> Result<RunsPage, Error> {
        let req = ListRunsRequest {
            flow_ref: opts.flow_ref,
            state: opts.state,
            page_size: opts.page_size,
            page_token: opts.page_token,
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |call_opts| {
                self.inner
                    .run
                    .list_runs_with_options(req.clone(), call_opts)
            })
            .await?
            .into_owned();
        Ok(RunsPage {
            runs: resp.runs.into_iter().map(RunInfo::from).collect(),
            next_page_token: resp.next_page_token,
        })
    }

    /// Lazily streams matching runs across all pages using `page_token` -> `next_page_token`.
    pub fn stream(
        &self,
        opts: ListRunsOptions,
    ) -> Pin<Box<dyn Stream<Item = Result<RunInfo, Error>> + Send + 'static>> {
        stream_runs(self.clone(), opts)
    }

    /// Polls `GetRun` with an adaptive schedule (`1s` < 30s, `2s` < 2m, `5s` thereafter,
    /// capped by `max_poll_interval`, ±20% jitter) until the run reaches a terminal state,
    /// hits a blocked state (when `stop_on_blocked` is true), or times out.
    pub async fn wait(
        &self,
        flow_ref: &str,
        run_number: i32,
        opts: WaitOptions,
    ) -> Result<RunSnapshot, Error> {
        wait_for_run(self, flow_ref, run_number, opts).await
    }

    /// Cancels an active run.
    pub async fn cancel(&self, flow_ref: &str, run_number: i32) -> Result<RunInfo, Error> {
        validate_flow_ref(flow_ref)?;
        validate_run_number(run_number)?;
        let req = CancelRunRequest {
            flow_ref: flow_ref.to_owned(),
            run_number,
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.run.cancel_run_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        expect_run(resp.run, &format!("CancelRun({flow_ref}#{run_number})"))
    }

    /// Retries a run (either the entire graph or only the failed frontier when `failed_only` is true).
    pub async fn retry(
        &self,
        flow_ref: &str,
        run_number: i32,
        failed_only: bool,
    ) -> Result<RunInfo, Error> {
        validate_flow_ref(flow_ref)?;
        validate_run_number(run_number)?;
        let req = RetryRunRequest {
            flow_ref: flow_ref.to_owned(),
            run_number,
            failed_only,
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.run.retry_run_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        expect_run(resp.run, &format!("RetryRun({flow_ref}#{run_number})"))
    }

    /// Approves a run blocked at the run level (e.g. untrusted fork PR, `run_ref = "<flow_ref>#<number>"`).
    pub async fn approve(&self, run_ref: &str) -> Result<RunInfo, Error> {
        validate_non_empty("run_ref", run_ref)?;
        let req = ApproveRunRequest {
            run_ref: run_ref.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.run.approve_run_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        expect_run(resp.run, &format!("ApproveRun({run_ref:?})"))
    }

    /// Unblocks an action-level `block:` or `input:` gate with optional field values.
    pub async fn unblock(
        &self,
        action_id: &str,
        fields: BTreeMap<String, String>,
    ) -> Result<ActionInfo, Error> {
        validate_non_empty("action_id", action_id)?;
        let req = UnblockActionRequest {
            action_id: action_id.to_owned(),
            fields: fields.into_iter().collect(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner
                    .run
                    .unblock_action_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.action
            .into_option()
            .map(ActionInfo::from)
            .ok_or_else(|| {
                Error::NotFound(format!(
                    "UnblockAction returned no action for {action_id:?}"
                ))
            })
    }

    /// Sets a key/value entry in a run's ephemeral metadata.
    pub async fn set_metadata(&self, run_id: &str, key: &str, value: &str) -> Result<(), Error> {
        validate_non_empty("run_id", run_id)?;
        validate_non_empty("key", key)?;
        let req = SetMetaDataRequest {
            run_id: run_id.to_owned(),
            key: key.to_owned(),
            value: value.to_owned(),
            ..Default::default()
        };
        let _ = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner.run.set_meta_data_with_options(req.clone(), opts)
            })
            .await?;
        Ok(())
    }

    /// Reads a key from a run's ephemeral metadata.
    pub async fn get_metadata(&self, run_id: &str, key: &str) -> Result<String, Error> {
        validate_non_empty("run_id", run_id)?;
        validate_non_empty("key", key)?;
        let req = GetMetaDataRequest {
            run_id: run_id.to_owned(),
            key: key.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner.run.get_meta_data_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(resp.value)
    }

    /// Publishes a Markdown annotation on a run (or a specific action when `action_id` is `Some`).
    pub async fn create_annotation(
        &self,
        run_id: &str,
        action_id: Option<&str>,
        style: AnnotationStyle,
        body: impl Into<String>,
    ) -> Result<Annotation, Error> {
        validate_non_empty("run_id", run_id)?;
        let body_str = body.into();
        let req = CreateAnnotationRequest {
            run_id: run_id.to_owned(),
            action_id: action_id.unwrap_or_default().to_owned(),
            style: style.as_str().to_owned(),
            body: body_str.clone(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner
                    .run
                    .create_annotation_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(resp
            .annotation
            .into_option()
            .map(Annotation::from)
            .unwrap_or_else(|| {
                Annotation::fallback(
                    run_id.to_owned(),
                    action_id.unwrap_or_default().to_owned(),
                    style,
                    body_str,
                )
            }))
    }
}
