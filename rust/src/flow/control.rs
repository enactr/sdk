//! Control-flow authored actions (`WaitAction`, `BlockAction`, `InputAction`,
//! `TriggerAction`, and `TriggerRunConfig`).

use std::collections::BTreeMap;

use serde::Serialize;

use super::common::{MatrixConfig, SoftFail};
use super::fields::{CommonFields, impl_common_builders};
use super::inputs::InputSpec;

/// Synchronization barrier action (`wait:`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct WaitAction {
    #[serde(flatten)]
    pub common: CommonFields,
    /// Always serialized (as `wait: null` when `None`) to satisfy the schema.
    pub wait: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continue_on_failure: Option<bool>,
}

impl WaitAction {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn continue_on_failure(mut self, cont: bool) -> Self {
        self.continue_on_failure = Some(cont);
        self
    }
}

impl_common_builders!(WaitAction, common);

/// Manual approval gate action (`block:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockAction {
    #[serde(flatten)]
    pub common: CommonFields,
    pub block: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<MatrixConfig>,
}

impl BlockAction {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            common: CommonFields::default(),
            block: label.into(),
            prompt: None,
            matrix: None,
        }
    }

    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    pub fn matrix(mut self, matrix: MatrixConfig) -> Self {
        self.matrix = Some(matrix);
        self
    }
}

impl_common_builders!(BlockAction, common);

/// Manual input collection gate action (`input:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InputAction {
    #[serde(flatten)]
    pub common: CommonFields,
    pub input: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, InputSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<MatrixConfig>,
}

impl InputAction {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            common: CommonFields::default(),
            input: label.into(),
            prompt: None,
            fields: BTreeMap::new(),
            matrix: None,
        }
    }

    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    pub fn field(mut self, name: impl Into<String>, spec: InputSpec) -> Self {
        self.fields.insert(name.into(), spec);
        self
    }

    pub fn matrix(mut self, matrix: MatrixConfig) -> Self {
        self.matrix = Some(matrix);
        self
    }
}

impl_common_builders!(InputAction, common);

/// Run parameters passed by [`TriggerAction`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TriggerRunConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub meta_data: BTreeMap<String, String>,
}

impl TriggerRunConfig {
    pub fn branch(mut self, branch: impl Into<String>) -> Self {
        self.branch = Some(branch.into());
        self
    }

    pub fn commit(mut self, commit: impl Into<String>) -> Self {
        self.commit = Some(commit.into());
        self
    }

    pub fn message(mut self, msg: impl Into<String>) -> Self {
        self.message = Some(msg.into());
        self
    }

    pub fn env_var(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.env.insert(k.into(), v.into());
        self
    }

    pub fn meta_data(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.meta_data.insert(k.into(), v.into());
        self
    }
}

/// Downstream flow trigger action (`trigger:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TriggerAction {
    #[serde(flatten)]
    pub common: CommonFields,
    pub trigger: String,
    #[serde(rename = "async", skip_serializing_if = "Option::is_none")]
    pub r#async: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<TriggerRunConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soft_fail: Option<SoftFail>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<MatrixConfig>,
}

impl TriggerAction {
    pub fn new(flow_ref: impl Into<String>) -> Self {
        Self {
            common: CommonFields::default(),
            trigger: flow_ref.into(),
            r#async: None,
            run: None,
            soft_fail: None,
            matrix: None,
        }
    }

    pub fn r#async(mut self, is_async: bool) -> Self {
        self.r#async = Some(is_async);
        self
    }

    pub fn run(mut self, cfg: TriggerRunConfig) -> Self {
        self.run = Some(cfg);
        self
    }

    pub fn soft_fail(mut self, soft_fail: impl Into<SoftFail>) -> Self {
        self.soft_fail = Some(soft_fail.into());
        self
    }

    pub fn matrix(mut self, matrix: MatrixConfig) -> Self {
        self.matrix = Some(matrix);
        self
    }
}

impl_common_builders!(TriggerAction, common);
