//! Flow listing and summary domain types.

use chrono::{DateTime, Utc};

use crate::generated::proto::enactr::v1 as pb;
use crate::transport::from_proto_ts;

/// Condition of a flow's most recent run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowHealth {
    Unspecified,
    Running,
    Passing,
    Failing,
    Blocked,
}

impl From<FlowHealth> for pb::FlowHealth {
    fn from(h: FlowHealth) -> Self {
        match h {
            FlowHealth::Unspecified => Self::FLOW_HEALTH_UNSPECIFIED,
            FlowHealth::Running => Self::FLOW_HEALTH_RUNNING,
            FlowHealth::Passing => Self::FLOW_HEALTH_PASSING,
            FlowHealth::Failing => Self::FLOW_HEALTH_FAILING,
            FlowHealth::Blocked => Self::FLOW_HEALTH_BLOCKED,
        }
    }
}

impl From<pb::FlowHealth> for FlowHealth {
    fn from(h: pb::FlowHealth) -> Self {
        match h {
            pb::FlowHealth::FLOW_HEALTH_UNSPECIFIED => Self::Unspecified,
            pb::FlowHealth::FLOW_HEALTH_RUNNING => Self::Running,
            pb::FlowHealth::FLOW_HEALTH_PASSING => Self::Passing,
            pb::FlowHealth::FLOW_HEALTH_FAILING => Self::Failing,
            pb::FlowHealth::FLOW_HEALTH_BLOCKED => Self::Blocked,
        }
    }
}

/// Sort order for `ListFlows`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlowSort {
    #[default]
    Unspecified,
    Name,
    LastRun,
}

impl From<FlowSort> for pb::FlowSort {
    fn from(s: FlowSort) -> Self {
        match s {
            FlowSort::Unspecified => Self::FLOW_SORT_UNSPECIFIED,
            FlowSort::Name => Self::FLOW_SORT_NAME,
            FlowSort::LastRun => Self::FLOW_SORT_LAST_RUN,
        }
    }
}

/// Summary information for an Enactr flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowInfo {
    pub id: String,
    pub workspace_id: String,
    pub flow_ref: String,
    pub source: String,
    pub owner: String,
    pub repo: String,
    pub path: String,
    pub file: String,
    pub display_name: String,
    pub state: String,
    pub health: FlowHealth,
    pub concurrency: i32,
    pub last_run_number: i32,
    pub last_run_at: Option<DateTime<Utc>>,
    pub next_scheduled_at: Option<DateTime<Utc>>,
    pub scheduled: bool,
    pub on_default_branch: bool,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<pb::Flow> for FlowInfo {
    fn from(f: pb::Flow) -> Self {
        let health = f
            .health
            .as_known()
            .map(FlowHealth::from)
            .unwrap_or(FlowHealth::Unspecified);
        Self {
            id: f.id,
            workspace_id: f.workspace_id,
            flow_ref: f.flow_ref,
            source: f.source,
            owner: f.owner,
            repo: f.repo,
            path: f.path,
            file: f.file,
            display_name: f.display_name,
            state: f.state,
            health,
            concurrency: f.concurrency,
            last_run_number: f.last_run_number,
            last_run_at: from_proto_ts(&f.last_run_at),
            next_scheduled_at: from_proto_ts(&f.next_scheduled_at),
            scheduled: f.scheduled,
            on_default_branch: f.on_default_branch,
            created_at: from_proto_ts(&f.created_at),
            updated_at: from_proto_ts(&f.updated_at),
        }
    }
}

/// Raw YAML definition and SHA returned by `flows().get_source()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowSource {
    pub content: String,
    pub sha: String,
}

/// Result returned by `flows().put()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutFlowResult {
    pub flow: FlowInfo,
    pub sha: String,
}

/// Filter and pagination options for `flows().list()` and `flows().stream()`.
#[derive(Debug, Clone, Default)]
pub struct ListFlowsOptions {
    pub page_size: i32,
    pub page_token: String,
    pub query: String,
    pub health: Vec<FlowHealth>,
    pub idle_days: i32,
    pub sort: FlowSort,
    pub repository_ref: String,
}

impl ListFlowsOptions {
    pub fn page_size(mut self, size: i32) -> Self {
        self.page_size = size;
        self
    }

    pub fn page_token(mut self, token: impl Into<String>) -> Self {
        self.page_token = token.into();
        self
    }

    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.query = query.into();
        self
    }

    pub fn health<I: IntoIterator<Item = FlowHealth>>(mut self, health: I) -> Self {
        self.health = health.into_iter().collect();
        self
    }

    pub fn idle_days(mut self, days: i32) -> Self {
        self.idle_days = days;
        self
    }

    pub fn sort(mut self, sort: FlowSort) -> Self {
        self.sort = sort;
        self
    }

    pub fn repository_ref(mut self, repo_ref: impl Into<String>) -> Self {
        self.repository_ref = repo_ref.into();
        self
    }
}

/// Single page returned by `flows().list()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowsPage {
    pub flows: Vec<FlowInfo>,
    pub next_page_token: String,
    pub total_count: i32,
}
