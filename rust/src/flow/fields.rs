//! Shared flattened field blocks (`CommonFields`, `TaskActionFields`) and builder macros.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Serialize;

use super::common::{DependencyRef, MatrixConfig, RetryConfig, Skip, SoftFail, StringOrList};
use super::notify::NotifyRule;
use super::permissions::Permissions;
use super::storage::{CheckoutConfig, StorageRef};
use super::triggers::opt_duration;

/// Fields common to all 11 authored action types.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CommonFields {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition_if: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<DependencyRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branches: Option<StringOrList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<Skip>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_dependency_failure: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notify: Vec<NotifyRule>,
}

/// Fields shared by pod-executing task actions (`command`, `build`, `helm`,
/// `terraform`, `kustomize`, `ai`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TaskActionFields {
    #[serde(flatten)]
    pub common: CommonFields,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub agents: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resources: Option<String>,
    #[serde(with = "opt_duration", skip_serializing_if = "Option::is_none")]
    pub timeout: Option<Duration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<MatrixConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry: Option<RetryConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soft_fail: Option<SoftFail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concurrency: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concurrency_group: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub secrets: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkout: Option<CheckoutConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Permissions>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pull: Vec<StorageRef>,
}

macro_rules! impl_common_builders {
    ($ty:ty, $field:ident) => {
        impl $ty {
            pub fn key(mut self, key: impl Into<String>) -> Self {
                self.$field.key = Some(key.into());
                self
            }

            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.$field.label = Some(label.into());
                self
            }

            pub fn condition_if(mut self, expr: impl Into<String>) -> Self {
                self.$field.condition_if = Some(expr.into());
                self
            }

            pub fn depends_on<I, D>(mut self, deps: I) -> Self
            where
                I: IntoIterator<Item = D>,
                D: Into<crate::flow::common::DependencyRef>,
            {
                self.$field.depends_on = deps.into_iter().map(Into::into).collect();
                self
            }

            pub fn branches(
                mut self,
                branches: impl Into<crate::flow::common::StringOrList>,
            ) -> Self {
                self.$field.branches = Some(branches.into());
                self
            }

            pub fn skip(mut self, skip: impl Into<crate::flow::common::Skip>) -> Self {
                self.$field.skip = Some(skip.into());
                self
            }

            pub fn allow_dependency_failure(mut self, allow: bool) -> Self {
                self.$field.allow_dependency_failure = Some(allow);
                self
            }

            pub fn notify(mut self, rule: crate::flow::notify::NotifyRule) -> Self {
                self.$field.notify.push(rule);
                self
            }
        }
    };
}

macro_rules! impl_task_builders {
    ($ty:ty) => {
        impl $ty {
            pub fn key(mut self, key: impl Into<String>) -> Self {
                self.task.common.key = Some(key.into());
                self
            }

            pub fn label(mut self, label: impl Into<String>) -> Self {
                self.task.common.label = Some(label.into());
                self
            }

            pub fn condition_if(mut self, expr: impl Into<String>) -> Self {
                self.task.common.condition_if = Some(expr.into());
                self
            }

            pub fn depends_on<I, D>(mut self, deps: I) -> Self
            where
                I: IntoIterator<Item = D>,
                D: Into<crate::flow::common::DependencyRef>,
            {
                self.task.common.depends_on = deps.into_iter().map(Into::into).collect();
                self
            }

            pub fn branches(
                mut self,
                branches: impl Into<crate::flow::common::StringOrList>,
            ) -> Self {
                self.task.common.branches = Some(branches.into());
                self
            }

            pub fn skip(mut self, skip: impl Into<crate::flow::common::Skip>) -> Self {
                self.task.common.skip = Some(skip.into());
                self
            }

            pub fn allow_dependency_failure(mut self, allow: bool) -> Self {
                self.task.common.allow_dependency_failure = Some(allow);
                self
            }

            pub fn notify(mut self, rule: crate::flow::notify::NotifyRule) -> Self {
                self.task.common.notify.push(rule);
                self
            }

            pub fn env_var(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
                self.task.env.insert(k.into(), v.into());
                self
            }

            pub fn agent(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
                self.task.agents.insert(k.into(), v.into());
                self
            }

            pub fn resources(mut self, profile: impl Into<String>) -> Self {
                self.task.resources = Some(profile.into());
                self
            }

            pub fn timeout(mut self, timeout: std::time::Duration) -> Self {
                self.task.timeout = Some(timeout);
                self
            }

            pub fn priority(mut self, priority: i32) -> Self {
                self.task.priority = Some(priority);
                self
            }

            pub fn matrix(mut self, matrix: crate::flow::common::MatrixConfig) -> Self {
                self.task.matrix = Some(matrix);
                self
            }

            pub fn retry(mut self, retry: crate::flow::common::RetryConfig) -> Self {
                self.task.retry = Some(retry);
                self
            }

            pub fn soft_fail(
                mut self,
                soft_fail: impl Into<crate::flow::common::SoftFail>,
            ) -> Self {
                self.task.soft_fail = Some(soft_fail.into());
                self
            }

            pub fn concurrency(mut self, limit: i32, group: impl Into<String>) -> Self {
                self.task.concurrency = Some(limit);
                self.task.concurrency_group = Some(group.into());
                self
            }

            pub fn secret(
                mut self,
                env_name: impl Into<String>,
                secret_ref: impl Into<String>,
            ) -> Self {
                self.task.secrets.insert(env_name.into(), secret_ref.into());
                self
            }

            pub fn variable(
                mut self,
                env_name: impl Into<String>,
                var_ref: impl Into<String>,
            ) -> Self {
                self.task.variables.insert(env_name.into(), var_ref.into());
                self
            }

            pub fn checkout(mut self, cfg: crate::flow::storage::CheckoutConfig) -> Self {
                self.task.checkout = Some(cfg);
                self
            }

            pub fn permissions(
                mut self,
                permissions: crate::flow::permissions::Permissions,
            ) -> Self {
                self.task.permissions = Some(permissions);
                self
            }

            pub fn pull(mut self, store_ref: impl Into<crate::flow::storage::StorageRef>) -> Self {
                self.task.pull.push(store_ref.into());
                self
            }
        }
    };
}

pub(crate) use impl_common_builders;
pub(crate) use impl_task_builders;
