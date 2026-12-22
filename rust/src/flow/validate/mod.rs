//! Offline structural validation for [`Flow`](super::Flow) and dynamic action slices.
//!
//! Executes in `O(V + E)` without network access, catching structural errors
//! before YAML emission or RPC submission.

mod rules;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::error::Error;

use super::Flow;
use super::actions::Action;
use super::permissions::validate_permissions;
use rules::{is_valid_action_key, validate_action_fields, validate_notify_rules};

/// Maximum flattened actions per flow or dynamic splice.
pub const MAX_ACTIONS: usize = 500;

/// Maximum top-level inputs or `InputAction` fields.
pub const MAX_INPUTS: usize = 25;

/// Maximum notification rules per scope.
pub const MAX_NOTIFY_RULES: usize = 10;

/// Maximum byte length of `NotifyRule::title`.
pub const MAX_NOTIFY_TITLE_BYTES: usize = 256;

/// Maximum byte length of `NotifyRule::message`.
pub const MAX_NOTIFY_MESSAGE_BYTES: usize = 4096;

/// Maximum cross-flow metadata imports per flow.
pub const MAX_METADATA_IMPORTS: usize = 64;

/// Maximum byte length of an action `concurrency_group`.
pub const MAX_CONCURRENCY_GROUP_BYTES: usize = 200;

/// Validates a complete [`Flow`] structurally offline.
pub(crate) fn validate_flow(flow: &Flow) -> Result<(), Error> {
    if flow.inputs.len() > MAX_INPUTS {
        return Err(Error::FlowValidation(format!(
            "flow declares {} inputs, exceeding limit of {MAX_INPUTS}",
            flow.inputs.len()
        )));
    }
    if flow.metadata.len() > MAX_METADATA_IMPORTS {
        return Err(Error::FlowValidation(format!(
            "flow declares {} metadata imports, exceeding limit of {MAX_METADATA_IMPORTS}",
            flow.metadata.len()
        )));
    }
    if let Some(c) = flow.concurrency
        && c < 1
    {
        return Err(Error::FlowValidation(format!(
            "flow concurrency must be >= 1, got {c}"
        )));
    }
    validate_notify_rules(&flow.notify, "flow.notify")?;
    validate_permissions(flow.permissions.as_ref(), "flow")?;
    validate_actions(&flow.actions)
}

/// Validates an action slice structurally offline (for both full flows and
/// `ActionContext::upload_actions`).
pub fn validate_actions(actions: &[Action]) -> Result<(), Error> {
    if actions.is_empty() {
        return Err(Error::FlowValidation(
            "actions list must not be empty".to_owned(),
        ));
    }

    let mut total_count = 0usize;
    let mut declared_keys = BTreeSet::new();
    let mut deps_by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut all_refs: Vec<(String, String)> = Vec::new();

    collect_and_check(
        actions,
        "actions",
        false,
        &mut total_count,
        &mut declared_keys,
        &mut deps_by_key,
        &mut all_refs,
    )?;

    if total_count > MAX_ACTIONS {
        return Err(Error::FlowValidation(format!(
            "flattened action count {total_count} exceeds limit of {MAX_ACTIONS}"
        )));
    }

    // Verify all depends_on targets resolve to declared keys.
    for (owner, dep_key) in &all_refs {
        if dep_key.is_empty() {
            return Err(Error::FlowValidation(format!(
                "{owner}: depends_on contains an empty key"
            )));
        }
        if !declared_keys.contains(dep_key) {
            return Err(Error::FlowValidation(format!(
                "{owner}: depends_on references unknown key {dep_key:?}"
            )));
        }
    }

    // Kahn's topological sort to verify acyclic DAG among keyed actions.
    check_acyclic(&declared_keys, &deps_by_key)
}

fn collect_and_check(
    actions: &[Action],
    prefix: &str,
    in_group: bool,
    total_count: &mut usize,
    declared_keys: &mut BTreeSet<String>,
    deps_by_key: &mut BTreeMap<String, Vec<String>>,
    all_refs: &mut Vec<(String, String)>,
) -> Result<(), Error> {
    for (i, action) in actions.iter().enumerate() {
        let loc = format!("{prefix}[{i}]");
        *total_count += 1;

        let common = action.common();
        validate_notify_rules(&common.notify, &format!("{loc}.notify"))?;

        if let Some(key) = common.key.as_deref() {
            if !is_valid_action_key(key) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: invalid action key {key:?} (must match ^[A-Za-z0-9][A-Za-z0-9._-]{{0,254}}$)"
                )));
            }
            if !declared_keys.insert(key.to_owned()) {
                return Err(Error::FlowValidation(format!(
                    "{loc}: duplicate action key {key:?}"
                )));
            }
            let dep_keys: Vec<String> = common
                .depends_on
                .iter()
                .map(|d| d.action_key().to_owned())
                .collect();
            deps_by_key.insert(key.to_owned(), dep_keys);
        }

        for dep in &common.depends_on {
            all_refs.push((loc.clone(), dep.action_key().to_owned()));
        }

        validate_action_fields(action, &loc, in_group)?;

        if let Action::Group(g) = action {
            collect_and_check(
                &g.actions,
                &format!("{loc}.actions"),
                true,
                total_count,
                declared_keys,
                deps_by_key,
                all_refs,
            )?;
        }
    }
    Ok(())
}

fn check_acyclic(
    keys: &BTreeSet<String>,
    deps_by_key: &BTreeMap<String, Vec<String>>,
) -> Result<(), Error> {
    let mut in_degree: BTreeMap<&str, usize> = keys.iter().map(|k| (k.as_str(), 0)).collect();
    let mut dependents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();

    for (node, deps) in deps_by_key {
        let mut seen_for_node = BTreeSet::new();
        for dep in deps {
            if dep == node {
                return Err(Error::FlowValidation(format!(
                    "cyclic depends_on detected: action {node:?} depends on itself"
                )));
            }
            if seen_for_node.insert(dep.as_str()) {
                dependents
                    .entry(dep.as_str())
                    .or_default()
                    .push(node.as_str());
                if let Some(deg) = in_degree.get_mut(node.as_str()) {
                    *deg += 1;
                }
            }
        }
    }

    let mut queue: VecDeque<&str> = in_degree
        .iter()
        .filter(|&(_, deg)| *deg == 0)
        .map(|(&k, _)| k)
        .collect();
    let mut visited = 0usize;

    while let Some(curr) = queue.pop_front() {
        visited += 1;
        if let Some(children) = dependents.get(curr) {
            for &child in children {
                if let Some(deg) = in_degree.get_mut(child) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(child);
                    }
                }
            }
        }
    }

    if visited != keys.len() {
        return Err(Error::FlowValidation(
            "cyclic depends_on detected in action graph".to_owned(),
        ));
    }

    Ok(())
}
