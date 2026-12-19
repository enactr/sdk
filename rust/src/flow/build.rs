//! First-class container image build action (`build:`).

use std::collections::BTreeMap;

use serde::Serialize;

use super::common::RegistryAuth;
use super::fields::{TaskActionFields, impl_task_builders};

/// Build cache mode for [`BuildSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildCacheMode {
    Registry,
    Local,
    None,
}

/// SLSA provenance attestation mode for [`BuildSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceMode {
    None,
    Min,
    Max,
}

/// TLS configuration for a remote BuildKit daemon.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildkitTls {
    pub ca: String,
    pub cert: String,
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub servername: Option<String>,
}

/// Remote BuildKit daemon configuration (either address string or detailed object).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum RemoteBuildkit {
    Addr(String),
    Detailed {
        #[serde(skip_serializing_if = "Option::is_none")]
        addr: Option<String>,
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        endpoints: BTreeMap<String, String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        tls: Option<BuildkitTls>,
    },
}

/// Specification block for [`BuildAction`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BuildSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dockerfile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry: Option<RegistryAuth>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache: Option<BuildCacheMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub push: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<ProvenanceMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sbom: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buildkit: Option<RemoteBuildkit>,
}

impl BuildSpec {
    pub fn new(context: impl Into<String>, dockerfile: impl Into<String>) -> Self {
        Self {
            context: Some(context.into()),
            dockerfile: Some(dockerfile.into()),
            ..Default::default()
        }
    }

    pub fn target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    pub fn platforms<I, S>(mut self, platforms: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.platforms = platforms.into_iter().map(Into::into).collect();
        self
    }

    pub fn tags<I, S>(mut self, tags: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.tags = tags.into_iter().map(Into::into).collect();
        self
    }

    pub fn arg(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.args.insert(k.into(), v.into());
        self
    }

    pub fn secret(mut self, secret: impl Into<String>) -> Self {
        self.secrets.push(secret.into());
        self
    }

    pub fn registry(mut self, auth: RegistryAuth) -> Self {
        self.registry = Some(auth);
        self
    }

    pub fn cache(mut self, mode: BuildCacheMode) -> Self {
        self.cache = Some(mode);
        self
    }

    pub fn push(mut self, push: bool) -> Self {
        self.push = Some(push);
        self
    }

    pub fn provenance(mut self, mode: ProvenanceMode) -> Self {
        self.provenance = Some(mode);
        self
    }

    pub fn sbom(mut self, sbom: bool) -> Self {
        self.sbom = Some(sbom);
        self
    }

    pub fn buildkit(mut self, bk: RemoteBuildkit) -> Self {
        self.buildkit = Some(bk);
        self
    }
}

/// First-class container image build action (`build:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildAction {
    #[serde(flatten)]
    pub task: TaskActionFields,
    pub build: BuildSpec,
}

impl BuildAction {
    pub fn new(label: impl Into<String>, build: BuildSpec) -> Self {
        let mut task = TaskActionFields::default();
        task.common.label = Some(label.into());
        Self { task, build }
    }
}

impl_task_builders!(BuildAction);
