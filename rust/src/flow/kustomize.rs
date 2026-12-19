//! First-class Kustomize deploy action (`kustomize:`).

use std::time::Duration;

use serde::Serialize;

use super::common::KubernetesAuth;
use super::deploy::{Approve, DeployMode};
use super::fields::{TaskActionFields, impl_task_builders};
use super::triggers::opt_duration;

/// Image override entry inside [`KustomizeSpec`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KustomizeImage {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}

impl KustomizeImage {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            new_name: None,
            new_tag: None,
            digest: None,
        }
    }

    pub fn new_name(mut self, name: impl Into<String>) -> Self {
        self.new_name = Some(name.into());
        self
    }

    pub fn new_tag(mut self, tag: impl Into<String>) -> Self {
        self.new_tag = Some(tag.into());
        self
    }

    pub fn digest(mut self, digest: impl Into<String>) -> Self {
        self.digest = Some(digest.into());
        self
    }
}

/// Specification block for [`KustomizeAction`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct KustomizeSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<DeployMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approve: Option<Approve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotate: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<KustomizeImage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_side: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub force_conflicts: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_manager: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prune: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_helm: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wait_for: Vec<String>,
    #[serde(with = "opt_duration", skip_serializing_if = "Option::is_none")]
    pub timeout: Option<Duration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kubernetes: Option<KubernetesAuth>,
}

impl KustomizeSpec {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: Some(path.into()),
            ..Default::default()
        }
    }

    pub fn mode(mut self, mode: DeployMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn approve(mut self, approve: impl Into<Approve>) -> Self {
        self.approve = Some(approve.into());
        self
    }

    pub fn annotate(mut self, annotate: bool) -> Self {
        self.annotate = Some(annotate);
        self
    }

    pub fn image(mut self, image: impl Into<String>) -> Self {
        self.image = Some(image.into());
        self
    }

    pub fn namespace(mut self, ns: impl Into<String>) -> Self {
        self.namespace = Some(ns.into());
        self
    }

    pub fn override_image(mut self, img: KustomizeImage) -> Self {
        self.images.push(img);
        self
    }

    pub fn server_side(mut self, ssa: bool) -> Self {
        self.server_side = Some(ssa);
        self
    }

    pub fn force_conflicts(mut self, force: bool) -> Self {
        self.force_conflicts = Some(force);
        self
    }

    pub fn field_manager(mut self, mgr: impl Into<String>) -> Self {
        self.field_manager = Some(mgr.into());
        self
    }

    pub fn prune(mut self, selector: impl Into<String>) -> Self {
        self.prune = Some(selector.into());
        self
    }

    pub fn enable_helm(mut self, enable: bool) -> Self {
        self.enable_helm = Some(enable);
        self
    }

    pub fn wait_for<I, S>(mut self, resources: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.wait_for = resources.into_iter().map(Into::into).collect();
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    pub fn kubernetes(mut self, auth: KubernetesAuth) -> Self {
        self.kubernetes = Some(auth);
        self
    }
}

/// First-class Kustomize action (`kustomize:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KustomizeAction {
    #[serde(flatten)]
    pub task: TaskActionFields,
    pub kustomize: KustomizeSpec,
}

impl KustomizeAction {
    pub fn new(label: impl Into<String>, kustomize: KustomizeSpec) -> Self {
        let mut task = TaskActionFields::default();
        task.common.label = Some(label.into());
        Self { task, kustomize }
    }
}

impl_task_builders!(KustomizeAction);
