//! Per-action, task, duration, key, and notification validation rules.

use std::time::Duration;

use crate::error::Error;

use super::super::actions::Action;
use super::super::common::StringOrList;
use super::super::deploy::{Approve, DeployMode};
use super::super::fields::TaskActionFields;
use super::super::notify::NotifyRule;
use super::super::permissions::validate_permissions;
use super::{
    MAX_CONCURRENCY_GROUP_BYTES, MAX_INPUTS, MAX_NOTIFY_MESSAGE_BYTES, MAX_NOTIFY_RULES,
    MAX_NOTIFY_TITLE_BYTES,
};

pub(super) fn is_valid_action_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 255
        && bytes[0].is_ascii_alphanumeric()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'.' | b'_' | b'-'))
}

pub(super) fn validate_action_fields(
    action: &Action,
    loc: &str,
    in_group: bool,
) -> Result<(), Error> {
    match action {
        Action::Command(cmd) => {
            validate_task_fields(&cmd.task, loc)?;
            if cmd.uses.is_some() && cmd.remote.is_some() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: `uses` and `remote` are mutually exclusive on CommandAction"
                )));
            }
            let empty_cmd = match &cmd.command {
                StringOrList::One(s) => s.trim().is_empty(),
                StringOrList::Many(v) => v.is_empty() || v.iter().any(|s| s.trim().is_empty()),
            };
            if empty_cmd {
                return Err(Error::FlowValidation(format!(
                    "{loc}: command must not be empty"
                )));
            }
            if cmd.parallelism == Some(0) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: parallelism must be >= 1"
                )));
            }
        }
        Action::Build(b) => validate_task_fields(&b.task, loc)?,
        Action::Helm(h) => {
            validate_task_fields(&h.task, loc)?;
            if h.helm.release.trim().is_empty() || h.helm.chart.trim().is_empty() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: helm.release and helm.chart must not be empty"
                )));
            }
            check_plan_approve(loc, "helm", h.helm.mode, h.helm.approve.as_ref())?;
            check_positive_duration(loc, "helm.timeout", h.helm.timeout)?;
        }
        Action::Terraform(t) => {
            validate_task_fields(&t.task, loc)?;
            check_plan_approve(
                loc,
                "terraform",
                t.terraform.mode,
                t.terraform.approve.as_ref(),
            )?;
            if t.terraform
                .dir
                .as_deref()
                .is_some_and(|d| d.trim().is_empty())
            {
                return Err(Error::FlowValidation(format!(
                    "{loc}: terraform.dir must not be empty"
                )));
            }
            if t.terraform.parallelism == Some(0) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: terraform.parallelism must be >= 1"
                )));
            }
            check_positive_duration(loc, "terraform.lock_timeout", t.terraform.lock_timeout)?;
        }
        Action::Kustomize(k) => {
            validate_task_fields(&k.task, loc)?;
            check_plan_approve(
                loc,
                "kustomize",
                k.kustomize.mode,
                k.kustomize.approve.as_ref(),
            )?;
            if k.kustomize
                .path
                .as_deref()
                .is_some_and(|p| p.trim().is_empty())
            {
                return Err(Error::FlowValidation(format!(
                    "{loc}: kustomize.path must not be empty"
                )));
            }
            check_positive_duration(loc, "kustomize.timeout", k.kustomize.timeout)?;
        }
        Action::Ai(a) => {
            validate_task_fields(&a.task, loc)?;
            if a.ai.model.trim().is_empty() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: ai.model must not be empty"
                )));
            }
            if a.ai.prompt.is_some() && a.ai.prompt_file.is_some() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: ai.prompt and ai.prompt_file are mutually exclusive"
                )));
            }
            if a.ai.max_tokens == Some(0) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: ai.max_tokens must be >= 1"
                )));
            }
            if a.ai.max_turns == Some(0) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: ai.max_turns must be >= 1"
                )));
            }
            if a.ai.max_tool_output_bytes == Some(0) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: ai.max_tool_output_bytes must be >= 1"
                )));
            }
            check_positive_duration(loc, "ai.tool_timeout", a.ai.tool_timeout)?;
            check_positive_duration(loc, "ai.max_wait", a.ai.max_wait)?;
        }
        Action::Block(blk) => {
            if blk.block.trim().is_empty() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: block label must not be empty"
                )));
            }
        }
        Action::Input(inp) => {
            if inp.input.trim().is_empty() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: input label must not be empty"
                )));
            }
            if inp.fields.len() > MAX_INPUTS {
                return Err(Error::FlowValidation(format!(
                    "{loc}: input action declares {} fields, exceeding limit of {MAX_INPUTS}",
                    inp.fields.len()
                )));
            }
        }
        Action::Trigger(trig) => {
            if trig.trigger.trim().is_empty() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: trigger flow_ref must not be empty"
                )));
            }
        }
        Action::Group(g) => {
            if in_group {
                return Err(Error::FlowValidation(format!(
                    "{loc}: nested group actions are not allowed"
                )));
            }
            if g.group.trim().is_empty() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: group label must not be empty"
                )));
            }
            if g.actions.is_empty() {
                return Err(Error::FlowValidation(format!(
                    "{loc}: group action must contain at least one child action"
                )));
            }
        }
        Action::Wait(_) => {}
    }
    Ok(())
}

fn validate_task_fields(task: &TaskActionFields, loc: &str) -> Result<(), Error> {
    check_positive_duration(loc, "timeout", task.timeout)?;
    validate_permissions(task.permissions.as_ref(), loc)?;

    if let Some(c) = task.concurrency {
        if c < 1 {
            return Err(Error::FlowValidation(format!(
                "{loc}: concurrency must be >= 1, got {c}"
            )));
        }
        let group_empty = task
            .concurrency_group
            .as_deref()
            .is_none_or(|g| g.trim().is_empty());
        if group_empty {
            return Err(Error::FlowValidation(format!(
                "{loc}: concurrency > 0 requires a non-empty concurrency_group"
            )));
        }
    }
    if let Some(group) = &task.concurrency_group
        && group.len() > MAX_CONCURRENCY_GROUP_BYTES
    {
        return Err(Error::FlowValidation(format!(
            "{loc}: concurrency_group length {} exceeds {MAX_CONCURRENCY_GROUP_BYTES} bytes",
            group.len()
        )));
    }
    if let Some(retry) = &task.retry {
        for rule in &retry.automatic {
            if rule.limit == Some(0) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: retry.automatic limit must be >= 1"
                )));
            }
        }
    }
    Ok(())
}

fn check_positive_duration(loc: &str, field: &str, dur: Option<Duration>) -> Result<(), Error> {
    if let Some(d) = dur {
        if d.as_secs() == 0 {
            return Err(Error::FlowValidation(format!(
                "{loc}: {field} duration must be at least 1s"
            )));
        }
        if d.subsec_nanos() != 0 {
            return Err(Error::FlowValidation(format!(
                "{loc}: {field} duration must be whole seconds (no sub-second precision)"
            )));
        }
    }
    Ok(())
}

fn check_plan_approve(
    loc: &str,
    kind: &str,
    mode: Option<DeployMode>,
    approve: Option<&Approve>,
) -> Result<(), Error> {
    if mode == Some(DeployMode::Plan) && approve.is_some_and(Approve::is_enabled) {
        return Err(Error::FlowValidation(format!(
            "{loc}: {kind} action cannot enable `approve` when `mode` is `plan`"
        )));
    }
    Ok(())
}

pub(super) fn validate_notify_rules(rules: &[NotifyRule], scope: &str) -> Result<(), Error> {
    if rules.len() > MAX_NOTIFY_RULES {
        return Err(Error::FlowValidation(format!(
            "{scope}: {} notify rules exceeds limit of {MAX_NOTIFY_RULES}",
            rules.len()
        )));
    }
    for (i, rule) in rules.iter().enumerate() {
        if !is_valid_channel_name(&rule.channel) {
            return Err(Error::FlowValidation(format!(
                "{scope}[{i}]: invalid channel name {:?} (must match ^[a-z0-9][a-z0-9_-]{{0,62}}$)",
                rule.channel
            )));
        }
        if let Some(title) = &rule.title
            && title.len() > MAX_NOTIFY_TITLE_BYTES
        {
            return Err(Error::FlowValidation(format!(
                "{scope}[{i}]: title length {} exceeds {MAX_NOTIFY_TITLE_BYTES} bytes",
                title.len()
            )));
        }
        if let Some(msg) = &rule.message
            && msg.len() > MAX_NOTIFY_MESSAGE_BYTES
        {
            return Err(Error::FlowValidation(format!(
                "{scope}[{i}]: message length {} exceeds {MAX_NOTIFY_MESSAGE_BYTES} bytes",
                msg.len()
            )));
        }
        for ev in &rule.on {
            if !ev.is_valid() {
                return Err(Error::FlowValidation(format!(
                    "{scope}[{i}]: unknown notify event {:?}",
                    ev.as_str()
                )));
            }
        }
    }
    Ok(())
}

fn is_valid_channel_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
}
