//! Notification routing rules (`notify:`) for flows and actions.

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};

/// Lifecycle events supported by [`NotifyRule`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifyEvent {
    Started,
    Succeeded,
    Failed,
    SoftFailed,
    Canceled,
    Blocked,
    Recovered,
    ApprovalRequired,
    /// Unrecognized event name caught by offline validation.
    Invalid(String),
}

impl NotifyEvent {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Started => "started",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::SoftFailed => "soft_failed",
            Self::Canceled => "canceled",
            Self::Blocked => "blocked",
            Self::Recovered => "recovered",
            Self::ApprovalRequired => "approval_required",
            Self::Invalid(s) => s.as_str(),
        }
    }

    pub fn is_valid(&self) -> bool {
        !matches!(self, Self::Invalid(_))
    }
}

impl From<&str> for NotifyEvent {
    fn from(s: &str) -> Self {
        match s {
            "started" => Self::Started,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            "soft_failed" => Self::SoftFailed,
            "canceled" => Self::Canceled,
            "blocked" => Self::Blocked,
            "recovered" => Self::Recovered,
            "approval_required" => Self::ApprovalRequired,
            other => Self::Invalid(other.to_owned()),
        }
    }
}

impl From<String> for NotifyEvent {
    fn from(s: String) -> Self {
        Self::from(s.as_str())
    }
}

impl Serialize for NotifyEvent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Slack-specific options on a [`NotifyRule`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SlackRuleOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thread: Option<bool>,
}

impl SlackRuleOptions {
    pub fn channel(mut self, channel: impl Into<String>) -> Self {
        self.channel = Some(channel.into());
        self
    }

    pub fn thread(mut self, thread: bool) -> Self {
        self.thread = Some(thread);
        self
    }
}

/// PagerDuty incident severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PagerDutySeverity {
    Critical,
    Error,
    Warning,
    Info,
}

/// PagerDuty-specific options on a [`NotifyRule`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PagerDutyRuleOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<PagerDutySeverity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dedup_key: Option<String>,
}

impl PagerDutyRuleOptions {
    pub fn critical(component: impl Into<String>) -> Self {
        Self {
            severity: Some(PagerDutySeverity::Critical),
            component: Some(component.into()),
            ..Default::default()
        }
    }

    pub fn severity(mut self, severity: PagerDutySeverity) -> Self {
        self.severity = Some(severity);
        self
    }

    pub fn component(mut self, component: impl Into<String>) -> Self {
        self.component = Some(component.into());
        self
    }

    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    pub fn class(mut self, class: impl Into<String>) -> Self {
        self.class = Some(class.into());
        self
    }

    pub fn dedup_key(mut self, key: impl Into<String>) -> Self {
        self.dedup_key = Some(key.into());
        self
    }
}

/// Notification routing rule attached to a flow or action (`notify:` list entry).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotifyRule {
    pub channel: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<NotifyEvent>,
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition_if: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub data: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slack: Option<SlackRuleOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pagerduty: Option<PagerDutyRuleOptions>,
}

impl NotifyRule {
    pub fn new(channel: impl Into<String>) -> Self {
        Self {
            channel: channel.into(),
            on: Vec::new(),
            condition_if: None,
            title: None,
            message: None,
            data: BTreeMap::new(),
            slack: None,
            pagerduty: None,
        }
    }

    pub fn events<I, E>(mut self, events: I) -> Self
    where
        I: IntoIterator<Item = E>,
        E: Into<NotifyEvent>,
    {
        self.on = events.into_iter().map(Into::into).collect();
        self
    }

    pub fn condition_if(mut self, expr: impl Into<String>) -> Self {
        self.condition_if = Some(expr.into());
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn data(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.data.insert(k.into(), v.into());
        self
    }

    pub fn slack(mut self, opts: SlackRuleOptions) -> Self {
        self.slack = Some(opts);
        self
    }

    pub fn pagerduty(mut self, opts: PagerDutyRuleOptions) -> Self {
        self.pagerduty = Some(opts);
        self
    }
}
