//! Run, action graph, annotation, dispatch input, and waiter domain types.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};

use crate::error::Error;
use crate::generated::proto::enactr::v1 as pb;
use crate::transport::from_proto_ts;

pub use super::types::{Annotation, AnnotationStyle};

pub(crate) fn expect_run(
    run: buffa::MessageField<pb::Run, buffa::Inline<pb::Run>>,
    context: &str,
) -> Result<RunInfo, Error> {
    run.into_option()
        .map(RunInfo::from)
        .ok_or_else(|| Error::NotFound(format!("{context} returned no run")))
}

/// Dispatch input declaration returned by `runs().get_dispatch_inputs()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchInput {
    pub name: String,
    pub input_type: String,
    pub description: String,
    pub required: bool,
    pub default: String,
    pub options: Vec<String>,
}

impl From<pb::DispatchInput> for DispatchInput {
    fn from(d: pb::DispatchInput) -> Self {
        Self {
            name: d.name,
            input_type: d.r#type,
            description: d.description,
            required: d.required,
            default: d.default,
            options: d.options,
        }
    }
}

/// Response from `runs().get_dispatch_inputs()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchInputs {
    pub git_ref: String,
    pub ref_type: String,
    pub sha: String,
    pub inputs: Vec<DispatchInput>,
}

/// Run record returned by `RunService`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunInfo {
    pub id: String,
    pub flow_id: String,
    pub number: i32,
    pub attempt: i32,
    pub state: String,
    pub is_terminal: bool,
    pub event_name: String,
    pub event_action: String,
    pub git_ref: String,
    pub ref_name: String,
    pub ref_type: String,
    pub sha: String,
    pub message: String,
    pub head_ref: String,
    pub base_ref: String,
    pub head_sha: String,
    pub pull_request_number: i32,
    pub actor: String,
    pub triggering_actor: String,
    pub trusted: bool,
    pub inputs: BTreeMap<String, String>,
    pub env: BTreeMap<String, String>,
    pub meta_data: BTreeMap<String, String>,
    pub created_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

impl From<pb::Run> for RunInfo {
    fn from(r: pb::Run) -> Self {
        Self {
            id: r.id,
            flow_id: r.flow_id,
            number: r.number,
            attempt: r.attempt,
            state: r.state,
            is_terminal: r.is_terminal,
            event_name: r.event_name,
            event_action: r.event_action,
            git_ref: r.r#ref,
            ref_name: r.ref_name,
            ref_type: r.ref_type,
            sha: r.sha,
            message: r.message,
            head_ref: r.head_ref,
            base_ref: r.base_ref,
            head_sha: r.head_sha,
            pull_request_number: r.pull_request_number,
            actor: r.actor,
            triggering_actor: r.triggering_actor,
            trusted: r.trusted,
            inputs: r.inputs.into_iter().collect(),
            env: r.env.into_iter().collect(),
            meta_data: r.meta_data.into_iter().collect(),
            created_at: from_proto_ts(&r.created_at),
            started_at: from_proto_ts(&r.started_at),
            finished_at: from_proto_ts(&r.finished_at),
        }
    }
}

/// Action node within a run snapshot or upload response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionInfo {
    pub id: String,
    pub run_id: String,
    pub key: String,
    pub label: String,
    pub action_type: String,
    pub state: String,
    pub is_terminal: bool,
    pub exit_code: i32,
    pub prompt: String,
    pub input_fields: Vec<DispatchInput>,
    pub error_type: String,
    pub error_reason: String,
    pub created_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

impl From<pb::Action> for ActionInfo {
    fn from(a: pb::Action) -> Self {
        Self {
            id: a.id,
            run_id: a.run_id,
            key: a.key,
            label: a.label,
            action_type: a.action_type,
            state: a.state,
            is_terminal: a.is_terminal,
            exit_code: a.exit_code,
            prompt: a.prompt,
            input_fields: a.input_fields.into_iter().map(Into::into).collect(),
            error_type: a.error_type,
            error_reason: a.error_reason,
            created_at: from_proto_ts(&a.created_at),
            started_at: from_proto_ts(&a.started_at),
            finished_at: from_proto_ts(&a.finished_at),
        }
    }
}

/// Entry kind inside an [`ActionGraph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionGraphEntryKind {
    #[default]
    Unspecified,
    Action,
    Group,
    Fanout,
    ExplicitWait,
    ImplicitConvergence,
}

impl From<pb::ActionGraphEntryKind> for ActionGraphEntryKind {
    fn from(k: pb::ActionGraphEntryKind) -> Self {
        match k {
            pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_UNSPECIFIED => Self::Unspecified,
            pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_ACTION => Self::Action,
            pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_GROUP => Self::Group,
            pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_FANOUT => Self::Fanout,
            pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_EXPLICIT_WAIT => Self::ExplicitWait,
            pb::ActionGraphEntryKind::ACTION_GRAPH_ENTRY_KIND_IMPLICIT_CONVERGENCE => {
                Self::ImplicitConvergence
            }
        }
    }
}

/// Fanout kind for fanout entries inside an [`ActionGraph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionGraphFanoutKind {
    #[default]
    Unspecified,
    Parallel,
    Matrix,
}

impl From<pb::ActionGraphFanoutKind> for ActionGraphFanoutKind {
    fn from(k: pb::ActionGraphFanoutKind) -> Self {
        match k {
            pb::ActionGraphFanoutKind::ACTION_GRAPH_FANOUT_KIND_UNSPECIFIED => Self::Unspecified,
            pb::ActionGraphFanoutKind::ACTION_GRAPH_FANOUT_KIND_PARALLEL => Self::Parallel,
            pb::ActionGraphFanoutKind::ACTION_GRAPH_FANOUT_KIND_MATRIX => Self::Matrix,
        }
    }
}

/// Entry inside a run's [`ActionGraph`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionGraphEntry {
    pub kind: ActionGraphEntryKind,
    pub level: i32,
    pub action: Option<ActionInfo>,
    pub fanout_kind: ActionGraphFanoutKind,
    pub aggregate_state: String,
    pub aggregate_started_at: Option<DateTime<Utc>>,
    pub aggregate_finished_at: Option<DateTime<Utc>>,
    pub count: i32,
    pub label: String,
}

/// Flattened action graph attached to a [`RunSnapshot`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionGraph {
    pub entries: Vec<ActionGraphEntry>,
}

impl From<pb::ActionGraph> for ActionGraph {
    fn from(g: pb::ActionGraph) -> Self {
        let entries = g
            .entries
            .into_iter()
            .map(|e| ActionGraphEntry {
                kind: e
                    .kind
                    .as_known()
                    .map(ActionGraphEntryKind::from)
                    .unwrap_or(ActionGraphEntryKind::Unspecified),
                level: e.level,
                action: e.action.into_option().map(ActionInfo::from),
                fanout_kind: e
                    .fanout_kind
                    .as_known()
                    .map(ActionGraphFanoutKind::from)
                    .unwrap_or(ActionGraphFanoutKind::Unspecified),
                aggregate_state: e.aggregate_state,
                aggregate_started_at: from_proto_ts(&e.aggregate_started_at),
                aggregate_finished_at: from_proto_ts(&e.aggregate_finished_at),
                count: e.count,
                label: e.label,
            })
            .collect();
        Self { entries }
    }
}

/// Full run state snapshot returned by `runs().get()` and `runs().wait()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSnapshot {
    pub run: RunInfo,
    pub graph: ActionGraph,
    pub commit_url: String,
    pub head_commit_url: String,
    pub pull_request_url: String,
    pub superseded_action_ids: BTreeMap<String, String>,
    pub annotations: Vec<Annotation>,
}

/// Parameters for `runs().create()`.
#[derive(Debug, Clone)]
pub struct CreateRunInput {
    pub flow_ref: String,
    pub git_ref: Option<String>,
    pub env: BTreeMap<String, String>,
    pub meta_data: BTreeMap<String, String>,
    pub inputs: BTreeMap<String, String>,
}

impl CreateRunInput {
    pub fn new(flow_ref: impl Into<String>) -> Self {
        Self {
            flow_ref: flow_ref.into(),
            git_ref: None,
            env: BTreeMap::new(),
            meta_data: BTreeMap::new(),
            inputs: BTreeMap::new(),
        }
    }

    pub fn git_ref(mut self, git_ref: impl Into<String>) -> Self {
        self.git_ref = Some(git_ref.into());
        self
    }

    pub fn env(mut self, env: BTreeMap<String, String>) -> Self {
        self.env = env;
        self
    }

    pub fn env_var(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.env.insert(k.into(), v.into());
        self
    }

    pub fn meta_data(mut self, meta_data: BTreeMap<String, String>) -> Self {
        self.meta_data = meta_data;
        self
    }

    pub fn inputs(mut self, inputs: BTreeMap<String, String>) -> Self {
        self.inputs = inputs;
        self
    }
}

/// Filter and pagination options for `runs().list()` and `runs().stream()`.
#[derive(Debug, Clone, Default)]
pub struct ListRunsOptions {
    pub flow_ref: String,
    pub state: String,
    pub page_size: i32,
    pub page_token: String,
}

impl ListRunsOptions {
    pub fn for_flow(flow_ref: impl Into<String>) -> Self {
        Self {
            flow_ref: flow_ref.into(),
            ..Default::default()
        }
    }

    pub fn state(mut self, state: impl Into<String>) -> Self {
        self.state = state.into();
        self
    }

    pub fn page_size(mut self, size: i32) -> Self {
        self.page_size = size;
        self
    }

    pub fn page_token(mut self, token: impl Into<String>) -> Self {
        self.page_token = token.into();
        self
    }
}

/// Single page returned by `runs().list()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunsPage {
    pub runs: Vec<RunInfo>,
    pub next_page_token: String,
}

/// Result returned by `ActionContext::upload_actions()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadActionsResult {
    pub actions_created: i32,
    pub inserted_actions: Vec<ActionInfo>,
}
