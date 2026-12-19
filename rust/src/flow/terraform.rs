//! First-class Terraform / OpenTofu action (`terraform:`).

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Serialize;

use super::deploy::{Approve, DeployMode};
use super::fields::{TaskActionFields, impl_task_builders};
use super::triggers::opt_duration;

/// IaC engine for [`TerraformSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IacEngine {
    Terraform,
    #[serde(rename = "opentofu")]
    OpenTofu,
}

/// Specification block for [`TerraformAction`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TerraformSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<IacEngine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<DeployMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approve: Option<Approve>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotate: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub var_files: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub vars: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub backend_config: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli_config_secret: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallelism: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh: Option<bool>,
    #[serde(with = "opt_duration", skip_serializing_if = "Option::is_none")]
    pub lock_timeout: Option<Duration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_plan: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_store: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_cache: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<String>,
}

impl TerraformSpec {
    pub fn new(dir: impl Into<String>) -> Self {
        Self {
            dir: Some(dir.into()),
            ..Default::default()
        }
    }

    pub fn engine(mut self, engine: IacEngine) -> Self {
        self.engine = Some(engine);
        self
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

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    pub fn workspace(mut self, workspace: impl Into<String>) -> Self {
        self.workspace = Some(workspace.into());
        self
    }

    pub fn var_files<I, S>(mut self, files: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.var_files = files.into_iter().map(Into::into).collect();
        self
    }

    pub fn var(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.vars.insert(k.into(), v.into());
        self
    }

    pub fn backend_config(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.backend_config.insert(k.into(), v.into());
        self
    }

    pub fn cli_config_secret(mut self, secret: impl Into<String>) -> Self {
        self.cli_config_secret = Some(secret.into());
        self
    }

    pub fn targets<I, S>(mut self, targets: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.targets = targets.into_iter().map(Into::into).collect();
        self
    }

    pub fn parallelism(mut self, n: u32) -> Self {
        self.parallelism = Some(n);
        self
    }

    pub fn refresh(mut self, refresh: bool) -> Self {
        self.refresh = Some(refresh);
        self
    }

    pub fn lock_timeout(mut self, d: Duration) -> Self {
        self.lock_timeout = Some(d);
        self
    }

    pub fn save_plan(mut self, save: bool) -> Self {
        self.save_plan = Some(save);
        self
    }

    pub fn plan_store(mut self, store: impl Into<String>) -> Self {
        self.plan_store = Some(store.into());
        self
    }

    pub fn plugin_cache(mut self, enabled: bool) -> Self {
        self.plugin_cache = Some(enabled);
        self
    }

    pub fn outputs<I, S>(mut self, outputs: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.outputs = outputs.into_iter().map(Into::into).collect();
        self
    }
}

/// First-class Terraform / OpenTofu action (`terraform:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TerraformAction {
    #[serde(flatten)]
    pub task: TaskActionFields,
    pub terraform: TerraformSpec,
}

impl TerraformAction {
    pub fn new(label: impl Into<String>, terraform: TerraformSpec) -> Self {
        let mut task = TaskActionFields::default();
        task.common.label = Some(label.into());
        Self { task, terraform }
    }
}

impl_task_builders!(TerraformAction);
