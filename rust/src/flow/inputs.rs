//! Flow inputs, resource profiles, and cross-flow metadata imports.

use serde::Serialize;

/// Input field type for dispatch inputs and `InputAction` fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InputType {
    String,
    Boolean,
    Number,
    Choice,
}

/// Typed default value for [`InputSpec`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum InputDefault {
    String(String),
    Number(f64),
    Bool(bool),
}

impl From<&str> for InputDefault {
    fn from(s: &str) -> Self {
        Self::String(s.to_owned())
    }
}

impl From<String> for InputDefault {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}

impl From<bool> for InputDefault {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<f64> for InputDefault {
    fn from(n: f64) -> Self {
        Self::Number(n)
    }
}

impl From<i64> for InputDefault {
    fn from(n: i64) -> Self {
        Self::Number(n as f64)
    }
}

/// Specification for a top-level flow dispatch input or `InputAction` field.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct InputSpec {
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub input_type: Option<InputType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<InputDefault>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

impl InputSpec {
    pub fn string() -> Self {
        Self {
            input_type: Some(InputType::String),
            ..Default::default()
        }
    }

    pub fn boolean() -> Self {
        Self {
            input_type: Some(InputType::Boolean),
            ..Default::default()
        }
    }

    pub fn number() -> Self {
        Self {
            input_type: Some(InputType::Number),
            ..Default::default()
        }
    }

    pub fn choice<I, S>(options: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            input_type: Some(InputType::Choice),
            options: options.into_iter().map(Into::into).collect(),
            ..Default::default()
        }
    }

    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn required(mut self, req: bool) -> Self {
        self.required = Some(req);
        self
    }

    pub fn default_value(mut self, val: impl Into<InputDefault>) -> Self {
        self.default = Some(val.into());
        self
    }
}

/// Compute resource sizing profile (`resources:` map entry).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ResourceSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<String>,
}

impl ResourceSpec {
    pub fn new(cpu: impl Into<String>, memory: impl Into<String>) -> Self {
        Self {
            cpu: Some(cpu.into()),
            memory: Some(memory.into()),
        }
    }
}

/// Cross-flow metadata import declaration (`metadata:` map entry).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MetadataImport {
    pub flow: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
}

impl MetadataImport {
    pub fn new(flow: impl Into<String>) -> Self {
        Self {
            flow: flow.into(),
            scope: None,
            keys: Vec::new(),
        }
    }

    pub fn scope(mut self, scope: impl Into<String>) -> Self {
        self.scope = Some(scope.into());
        self
    }

    pub fn keys<I, S>(mut self, keys: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keys = keys.into_iter().map(Into::into).collect();
        self
    }
}
