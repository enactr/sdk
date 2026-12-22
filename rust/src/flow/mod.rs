//! Forward-only Enactr flow and dynamic action authoring AST, offline
//! structural validation, and canonical YAML/JSON emission.
//!
//! Compiles cleanly with `--no-default-features --features flow` (zero async
//! runtime or network dependencies).

mod actions;
mod ai;
mod build;
mod common;
mod control;
mod deploy;
mod fields;
mod inputs;
mod kustomize;
mod notify;
mod permissions;
mod storage;
mod terraform;
mod triggers;
mod validate;

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::error::Error;

pub use actions::{Action, CommandAction, GroupAction};
pub use ai::{AiAction, AiContextValue, AiMode, AiSpec};
pub use build::{
    BuildAction, BuildCacheMode, BuildSpec, BuildkitTls, ProvenanceMode, RemoteBuildkit,
};
pub use common::{
    AutoRetry, DependencyRef, ExitStatusMatch, KubernetesAuth, MatrixAdjustment, MatrixConfig,
    RegistryAuth, RetryConfig, Skip, SoftFail, SoftFailEntry, StringOrList,
};
pub use control::{BlockAction, InputAction, TriggerAction, TriggerRunConfig, WaitAction};
pub use deploy::{Approve, DeployMode, HelmAction, HelmRepoAuth, HelmSpec};
pub use fields::{CommonFields, TaskActionFields};
pub use inputs::{InputDefault, InputSpec, InputType, MetadataImport, ResourceSpec};
pub use kustomize::{KustomizeAction, KustomizeImage, KustomizeSpec};
pub use notify::{
    NotifyEvent, NotifyRule, PagerDutyRuleOptions, PagerDutySeverity, SlackRuleOptions,
};
pub use permissions::{PermissionLevel, Permissions};
pub use storage::{
    CheckoutConfig, CommitVerification, HttpStorageBackend, LocalStorageBackend, S3StorageBackend,
    StorageAuth, StorageConfig, StorageRef, StorageScope, Submodules,
};
pub use terraform::{IacEngine, TerraformAction, TerraformSpec};
pub use triggers::{PushTrigger, ScheduleTrigger, TriggerEvent, Triggers};
pub use validate::{
    MAX_ACTIONS, MAX_INPUTS, MAX_METADATA_IMPORTS, MAX_NOTIFY_MESSAGE_BYTES, MAX_NOTIFY_RULES,
    MAX_NOTIFY_TITLE_BYTES, validate_actions,
};

/// Forward-only Enactr flow definition builder.
///
/// Emits canonical YAML or JSON validated against `schemas/flow.v1.schema.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Flow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Triggers>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, InputSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uses: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub agents: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub secrets: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<StorageConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache: Option<bool>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub resources: BTreeMap<String, ResourceSpec>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, MetadataImport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concurrency: Option<i32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notify: Vec<NotifyRule>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checkout: Option<CheckoutConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Permissions>,
    pub actions: Vec<Action>,
}

impl Flow {
    /// Creates a new [`Flow`] with a display name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            ..Default::default()
        }
    }

    pub fn on(mut self, triggers: Triggers) -> Self {
        self.on = Some(triggers);
        self
    }

    pub fn input(mut self, name: impl Into<String>, spec: InputSpec) -> Self {
        self.inputs.insert(name.into(), spec);
        self
    }

    pub fn uses(mut self, image: impl Into<String>) -> Self {
        self.uses = Some(image.into());
        self
    }

    pub fn env_var(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.env.insert(k.into(), v.into());
        self
    }

    pub fn agent(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.agents.insert(k.into(), v.into());
        self
    }

    pub fn secret(mut self, env_name: impl Into<String>, secret_ref: impl Into<String>) -> Self {
        self.secrets.insert(env_name.into(), secret_ref.into());
        self
    }

    pub fn variable(mut self, env_name: impl Into<String>, var_ref: impl Into<String>) -> Self {
        self.variables.insert(env_name.into(), var_ref.into());
        self
    }

    pub fn storage(mut self, storage: StorageConfig) -> Self {
        self.storage = Some(storage);
        self
    }

    pub fn cache(mut self, enabled: bool) -> Self {
        self.cache = Some(enabled);
        self
    }

    pub fn resource(mut self, name: impl Into<String>, spec: ResourceSpec) -> Self {
        self.resources.insert(name.into(), spec);
        self
    }

    pub fn import_metadata(mut self, alias: impl Into<String>, imp: MetadataImport) -> Self {
        self.metadata.insert(alias.into(), imp);
        self
    }

    pub fn concurrency(mut self, limit: i32) -> Self {
        self.concurrency = Some(limit);
        self
    }

    pub fn notify(mut self, rule: NotifyRule) -> Self {
        self.notify.push(rule);
        self
    }

    pub fn checkout(mut self, cfg: CheckoutConfig) -> Self {
        self.checkout = Some(cfg);
        self
    }

    pub fn permissions(mut self, permissions: Permissions) -> Self {
        self.permissions = Some(permissions);
        self
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, action: impl Into<Action>) -> Self {
        self.actions.push(action.into());
        self
    }

    /// Runs offline structural validation (`O(V + E)`).
    pub fn validate(&self) -> Result<(), Error> {
        validate::validate_flow(self)
    }

    /// Validates and serializes this flow to canonical YAML (no anchors or merge keys).
    pub fn to_yaml(&self) -> Result<String, Error> {
        self.validate()?;
        serde_norway::to_string(self)
            .map_err(|e| Error::FlowValidation(format!("failed to serialize flow YAML: {e}")))
    }

    /// Validates and serializes this flow to canonical JSON.
    pub fn to_json(&self) -> Result<String, Error> {
        self.validate()?;
        serde_json::to_string_pretty(self)
            .map_err(|e| Error::FlowValidation(format!("failed to serialize flow JSON: {e}")))
    }

    /// Validates and writes this flow's YAML to `path`.
    pub fn write_yaml(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let yaml = self.to_yaml()?;
        std::fs::write(path, yaml)
            .map_err(|e| Error::Config(format!("failed to write flow YAML: {e}")))
    }
}

#[derive(Serialize)]
struct ActionsFragment<'a> {
    actions: &'a [Action],
}

/// Validates and serializes a dynamic `actions:` slice to canonical YAML suitable
/// for `ActionContext::upload_actions`.
///
/// Inherited from parent flow: `uses`, `agents`, `storage`, `resources`, `checkout`, `cache`.
/// NOT inherited: flow-level `env`, `secrets`, `variables`.
pub fn actions_to_yaml(actions: &[Action]) -> Result<String, Error> {
    validate_actions(actions)?;
    serde_norway::to_string(&ActionsFragment { actions })
        .map_err(|e| Error::FlowValidation(format!("failed to serialize actions YAML: {e}")))
}
