//! Flow trigger definitions (`on:` block) and Enactr duration serialization.

use std::time::Duration;

use serde::Serialize;

use super::common::StringOrList;

/// Formats a [`Duration`] in Enactr's `^([0-9]+[hms])+$` grammar (e.g. `30m`, `1h30m`, `45s`).
pub(crate) fn format_duration(d: Duration) -> String {
    let total = d.as_secs();
    if total == 0 {
        return "0s".to_owned();
    }
    let hours = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    let mut out = String::new();
    if hours > 0 {
        out.push_str(&format!("{hours}h"));
    }
    if mins > 0 {
        out.push_str(&format!("{mins}m"));
    }
    if secs > 0 {
        out.push_str(&format!("{secs}s"));
    }
    out
}

pub(crate) mod opt_duration {
    use std::time::Duration;

    use serde::Serializer;

    use super::format_duration;

    pub fn serialize<S: Serializer>(val: &Option<Duration>, s: S) -> Result<S::Ok, S::Error> {
        match val {
            Some(d) => s.serialize_str(&format_duration(*d)),
            None => s.serialize_none(),
        }
    }
}

/// Flow trigger definitions (`on:` block).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Triggers {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub push: Option<TriggerEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<TriggerEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull_request_target: Option<TriggerEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<TriggerEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_group: Option<TriggerEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository_dispatch: Option<TriggerEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow_run: Option<TriggerEvent>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub schedule: Vec<ScheduleTrigger>,
}

impl Triggers {
    pub fn push(mut self, event: TriggerEvent) -> Self {
        self.push = Some(event);
        self
    }

    pub fn pull_request(mut self, event: TriggerEvent) -> Self {
        self.pull_request = Some(event);
        self
    }

    pub fn pull_request_target(mut self, event: TriggerEvent) -> Self {
        self.pull_request_target = Some(event);
        self
    }

    pub fn release(mut self, event: TriggerEvent) -> Self {
        self.release = Some(event);
        self
    }

    pub fn merge_group(mut self, event: TriggerEvent) -> Self {
        self.merge_group = Some(event);
        self
    }

    pub fn repository_dispatch(mut self, event: TriggerEvent) -> Self {
        self.repository_dispatch = Some(event);
        self
    }

    pub fn workflow_run(mut self, event: TriggerEvent) -> Self {
        self.workflow_run = Some(event);
        self
    }

    pub fn schedule(mut self, trigger: ScheduleTrigger) -> Self {
        self.schedule.push(trigger);
        self
    }
}

/// Event filter for push, pull_request, release, etc.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TriggerEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branches: Option<StringOrList>,
    #[serde(rename = "branches-ignore", skip_serializing_if = "Option::is_none")]
    pub branches_ignore: Option<StringOrList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<StringOrList>,
    #[serde(rename = "paths-ignore", skip_serializing_if = "Option::is_none")]
    pub paths_ignore: Option<StringOrList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<StringOrList>,
    #[serde(rename = "tags-ignore", skip_serializing_if = "Option::is_none")]
    pub tags_ignore: Option<StringOrList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub types: Option<StringOrList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflows: Option<StringOrList>,
}

/// Convenience alias for `push:` trigger construction (`PushTrigger::branches(["main"])`).
pub type PushTrigger = TriggerEvent;

impl TriggerEvent {
    pub fn branches<I, S>(branches: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            branches: Some(StringOrList::Many(
                branches.into_iter().map(Into::into).collect(),
            )),
            ..Default::default()
        }
    }

    pub fn with_branches<I, S>(mut self, branches: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.branches = Some(StringOrList::Many(
            branches.into_iter().map(Into::into).collect(),
        ));
        self
    }

    pub fn branches_ignore<I, S>(mut self, branches: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.branches_ignore = Some(StringOrList::Many(
            branches.into_iter().map(Into::into).collect(),
        ));
        self
    }

    pub fn paths<I, S>(mut self, paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.paths = Some(StringOrList::Many(
            paths.into_iter().map(Into::into).collect(),
        ));
        self
    }

    pub fn paths_ignore<I, S>(mut self, paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.paths_ignore = Some(StringOrList::Many(
            paths.into_iter().map(Into::into).collect(),
        ));
        self
    }

    pub fn tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.tags = Some(StringOrList::Many(
            tags.into_iter().map(Into::into).collect(),
        ));
        self
    }

    pub fn types<I, S>(mut self, types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.types = Some(StringOrList::Many(
            types.into_iter().map(Into::into).collect(),
        ));
        self
    }
}

/// Cron schedule trigger entry under `on.schedule`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScheduleTrigger {
    pub cron: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

impl ScheduleTrigger {
    pub fn new(cron: impl Into<String>) -> Self {
        Self {
            cron: cron.into(),
            timezone: None,
        }
    }

    pub fn timezone(mut self, tz: impl Into<String>) -> Self {
        self.timezone = Some(tz.into());
        self
    }
}
