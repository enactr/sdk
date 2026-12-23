//! Kernel-sandboxed AI action (`ai:`).

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Serialize;

use super::common::KubernetesAuth;
use super::fields::{TaskActionFields, impl_task_builders};
use super::triggers::opt_duration;

/// Capability mode for an [`AiAction`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AiMode {
    Read,
    Mutate,
}

/// Output contract for an [`AiAction`] (`text` or `verdict`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AiOutput {
    Text,
    Verdict,
}

/// Context value injected into an [`AiSpec`] (`string` or `{ from_metadata: <key> }`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum AiContextValue {
    Literal(String),
    FromMetadata { from_metadata: String },
}

impl AiContextValue {
    pub fn from_metadata(key: impl Into<String>) -> Self {
        Self::FromMetadata {
            from_metadata: key.into(),
        }
    }
}

impl From<&str> for AiContextValue {
    fn from(s: &str) -> Self {
        Self::Literal(s.to_owned())
    }
}

impl From<String> for AiContextValue {
    fn from(s: String) -> Self {
        Self::Literal(s)
    }
}

/// Specification block for [`AiAction`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AiSpec {
    pub model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<AiMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<AiOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_file: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub context: BTreeMap<String, AiContextValue>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub namespaces: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_turns: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    #[serde(with = "opt_duration", skip_serializing_if = "Option::is_none")]
    pub tool_timeout: Option<Duration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tool_output_bytes: Option<u64>,
    #[serde(with = "opt_duration", skip_serializing_if = "Option::is_none")]
    pub max_wait: Option<Duration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotate: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kubernetes: Option<KubernetesAuth>,
}

impl AiSpec {
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            provider: None,
            base_url: None,
            api_key: None,
            mode: None,
            output: None,
            prompt: None,
            prompt_file: None,
            context: BTreeMap::new(),
            namespaces: Vec::new(),
            temperature: None,
            max_tokens: None,
            max_turns: None,
            reasoning_effort: None,
            tool_timeout: None,
            max_tool_output_bytes: None,
            max_wait: None,
            annotate: None,
            image: None,
            kubernetes: None,
        }
    }

    pub fn provider(mut self, provider: impl Into<String>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());
        self
    }

    pub fn api_key(mut self, secret_ref: impl Into<String>) -> Self {
        self.api_key = Some(secret_ref.into());
        self
    }

    pub fn mode(mut self, mode: AiMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn output(mut self, output: AiOutput) -> Self {
        self.output = Some(output);
        self
    }

    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    pub fn prompt_file(mut self, path: impl Into<String>) -> Self {
        self.prompt_file = Some(path.into());
        self
    }

    pub fn context(mut self, k: impl Into<String>, v: impl Into<AiContextValue>) -> Self {
        self.context.insert(k.into(), v.into());
        self
    }

    pub fn namespaces<I, S>(mut self, namespaces: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.namespaces = namespaces.into_iter().map(Into::into).collect();
        self
    }

    pub fn temperature(mut self, temp: f64) -> Self {
        self.temperature = Some(temp);
        self
    }

    pub fn max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = Some(tokens);
        self
    }

    pub fn max_turns(mut self, turns: u32) -> Self {
        self.max_turns = Some(turns);
        self
    }

    pub fn reasoning_effort(mut self, effort: impl Into<String>) -> Self {
        self.reasoning_effort = Some(effort.into());
        self
    }

    pub fn tool_timeout(mut self, timeout: Duration) -> Self {
        self.tool_timeout = Some(timeout);
        self
    }

    pub fn max_tool_output_bytes(mut self, bytes: u64) -> Self {
        self.max_tool_output_bytes = Some(bytes);
        self
    }

    pub fn max_wait(mut self, duration: Duration) -> Self {
        self.max_wait = Some(duration);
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

    pub fn kubernetes(mut self, auth: KubernetesAuth) -> Self {
        self.kubernetes = Some(auth);
        self
    }
}

/// First-class AI action (`ai:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AiAction {
    #[serde(flatten)]
    pub task: TaskActionFields,
    pub ai: AiSpec,
}

impl AiAction {
    pub fn new(label: impl Into<String>, ai: AiSpec) -> Self {
        let mut task = TaskActionFields::default();
        task.common.label = Some(label.into());
        Self { task, ai }
    }
}

impl_task_builders!(AiAction);
