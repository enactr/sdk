//! Offline structural DAG validation for [`Flow`](super::Flow) and dynamic action slices.
//!
//! Executes in `O(V + E)` without network access, checking non-empty actions,
//! unique keys, and valid, acyclic `depends_on` references. Semantic field
//! validation, limits, and installation checks are enforced server-side.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::error::Error;

use super::Flow;
use super::actions::Action;

/// Validates structural DAG invariants of a [`Flow`] offline.
pub(crate) fn validate_flow(flow: &Flow) -> Result<(), Error> {
    validate_actions(&flow.actions)
}

/// Validates structural DAG invariants of an action slice offline (for both
/// full flows and `ActionContext::upload_actions`).
pub fn validate_actions(actions: &[Action]) -> Result<(), Error> {
    if actions.is_empty() {
        return Err(Error::FlowValidation(
            "actions list must not be empty".to_owned(),
        ));
    }

    let mut declared_keys = BTreeSet::new();
    let mut deps_by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut all_refs: Vec<(String, String)> = Vec::new();

    collect_and_check(
        actions,
        "actions",
        &mut declared_keys,
        &mut deps_by_key,
        &mut all_refs,
    )?;

    // Verify all depends_on targets resolve to declared keys.
    for (owner, dep_key) in &all_refs {
        if dep_key.trim().is_empty() {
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
    declared_keys: &mut BTreeSet<String>,
    deps_by_key: &mut BTreeMap<String, Vec<String>>,
    all_refs: &mut Vec<(String, String)>,
) -> Result<(), Error> {
    for (i, action) in actions.iter().enumerate() {
        let loc = format!("{prefix}[{i}]");
        let common = action.common();

        if let Some(key) = common.key.as_deref()
            && !key.is_empty()
        {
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

        if let Action::Group(g) = action {
            collect_and_check(
                &g.actions,
                &format!("{loc}.actions"),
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
