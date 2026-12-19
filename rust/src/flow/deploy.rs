//! Shared deploy controls (`DeployMode`, `Approve`) and [`HelmAction`].

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Serialize;

use super::common::{KubernetesAuth, RegistryAuth};
use super::fields::{TaskActionFields, impl_task_builders};
use super::triggers::opt_duration;

/// Execution mode for `Helm`, `Terraform`, and `Kustomize` actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeployMode {
    Apply,
    Plan,
    Destroy,
}

/// Optional manual approval gate on `Helm`, `Terraform`, and `Kustomize` actions.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Approve {
    Bool(bool),
    Prompt { prompt: String },
}

impl Approve {
    pub fn prompt(prompt: impl Into<String>) -> Self {
        Self::Prompt {
            prompt: prompt.into(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Prompt { .. } => true,
        }
    }
}

impl From<bool> for Approve {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

/// Basic authentication for an HTTP Helm chart repository.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HelmRepoAuth {
    pub username: String,
    pub password: String,
}

impl HelmRepoAuth {
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
        }
    }
}

/// Specification block for [`HelmAction`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HelmSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<DeployMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approve: Option<Approve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotate: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub release: String,
    pub chart: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo_auth: Option<HelmRepoAuth>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry: Option<RegistryAuth>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_namespace: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub set: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub set_string: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atomic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait: Option<bool>,
    #[serde(with = "opt_duration", skip_serializing_if = "Option::is_none")]
    pub timeout: Option<Duration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history_max: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependency_update: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kubernetes: Option<KubernetesAuth>,
}

impl HelmSpec {
    pub fn new(release: impl Into<String>, chart: impl Into<String>) -> Self {
        Self {
            mode: None,
            approve: None,
            annotate: None,
            image: None,
            release: release.into(),
            chart: chart.into(),
            repo: None,
            repo_auth: None,
            registry: None,
            version: None,
            namespace: None,
            create_namespace: None,
            values: Vec::new(),
            set: BTreeMap::new(),
            set_string: BTreeMap::new(),
            atomic: None,
            wait: None,
            timeout: None,
            history_max: None,
            dependency_update: None,
            test: None,
            kubernetes: None,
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

    pub fn repo(mut self, repo: impl Into<String>) -> Self {
        self.repo = Some(repo.into());
        self
    }

    pub fn repo_auth(mut self, auth: HelmRepoAuth) -> Self {
        self.repo_auth = Some(auth);
        self
    }

    pub fn registry(mut self, auth: RegistryAuth) -> Self {
        self.registry = Some(auth);
        self
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    pub fn namespace(mut self, ns: impl Into<String>) -> Self {
        self.namespace = Some(ns.into());
        self
    }

    pub fn create_namespace(mut self, create: bool) -> Self {
        self.create_namespace = Some(create);
        self
    }

    pub fn values<I, S>(mut self, files: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.values = files.into_iter().map(Into::into).collect();
        self
    }

    pub fn set(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.set.insert(k.into(), v.into());
        self
    }

    pub fn set_string(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.set_string.insert(k.into(), v.into());
        self
    }

    pub fn atomic(mut self, atomic: bool) -> Self {
        self.atomic = Some(atomic);
        self
    }

    pub fn wait(mut self, wait: bool) -> Self {
        self.wait = Some(wait);
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    pub fn history_max(mut self, max: u32) -> Self {
        self.history_max = Some(max);
        self
    }

    pub fn dependency_update(mut self, update: bool) -> Self {
        self.dependency_update = Some(update);
        self
    }

    pub fn test(mut self, test: bool) -> Self {
        self.test = Some(test);
        self
    }

    pub fn kubernetes(mut self, auth: KubernetesAuth) -> Self {
        self.kubernetes = Some(auth);
        self
    }
}

/// First-class Helm deployment action (`helm:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HelmAction {
    #[serde(flatten)]
    pub task: TaskActionFields,
    pub helm: HelmSpec,
}

impl HelmAction {
    pub fn new(label: impl Into<String>, helm: HelmSpec) -> Self {
        let mut task = TaskActionFields::default();
        task.common.label = Some(label.into());
        Self { task, helm }
    }
}

impl_task_builders!(HelmAction);
