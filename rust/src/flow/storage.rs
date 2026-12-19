//! Artifact/cache storage backends and git checkout configuration.

use serde::{Serialize, Serializer};

/// Storage scope (`run` or `global`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageScope {
    Run,
    Global,
}

/// Flow-level artifact/cache storage backend definitions (`storage:`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StorageConfig {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub s3: Vec<S3StorageBackend>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub local: Vec<LocalStorageBackend>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub http: Vec<HttpStorageBackend>,
}

impl StorageConfig {
    pub fn s3(mut self, backend: S3StorageBackend) -> Self {
        self.s3.push(backend);
        self
    }

    pub fn local(mut self, backend: LocalStorageBackend) -> Self {
        self.local.push(backend);
        self
    }

    pub fn http(mut self, backend: HttpStorageBackend) -> Self {
        self.http.push(backend);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct S3StorageBackend {
    pub name: String,
    pub bucket: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub create_bucket: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<StorageScope>,
}

impl S3StorageBackend {
    pub fn new(name: impl Into<String>, bucket: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            bucket: bucket.into(),
            region: None,
            endpoint: None,
            path: None,
            create_bucket: None,
            scope: None,
        }
    }

    pub fn region(mut self, region: impl Into<String>) -> Self {
        self.region = Some(region.into());
        self
    }

    pub fn endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = Some(endpoint.into());
        self
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn create_bucket(mut self, create: bool) -> Self {
        self.create_bucket = Some(create);
        self
    }

    pub fn scope(mut self, scope: StorageScope) -> Self {
        self.scope = Some(scope);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LocalStorageBackend {
    pub name: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<StorageScope>,
}

impl LocalStorageBackend {
    pub fn new(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            scope: None,
        }
    }

    pub fn scope(mut self, scope: StorageScope) -> Self {
        self.scope = Some(scope);
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StorageAuth {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_env: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HttpStorageBackend {
    pub name: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth: Option<StorageAuth>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<StorageScope>,
}

impl HttpStorageBackend {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            auth: None,
            scope: None,
        }
    }

    pub fn auth(mut self, auth: StorageAuth) -> Self {
        self.auth = Some(auth);
        self
    }

    pub fn scope(mut self, scope: StorageScope) -> Self {
        self.scope = Some(scope);
        self
    }
}

/// Action-level artifact `pull:` / `push:` reference.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum StorageRef {
    Store(String),
    Detailed {
        store: String,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        paths: Vec<String>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        exclude: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<String>,
    },
}

impl From<&str> for StorageRef {
    fn from(s: &str) -> Self {
        Self::Store(s.to_owned())
    }
}

impl From<String> for StorageRef {
    fn from(s: String) -> Self {
        Self::Store(s)
    }
}

/// Git submodule checkout mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submodules {
    Bool(bool),
    Recursive,
}

impl Serialize for Submodules {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Bool(b) => serializer.serialize_bool(*b),
            Self::Recursive => serializer.serialize_str("recursive"),
        }
    }
}

/// Commit signature verification mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitVerification {
    Strict,
    Off,
}

/// Git checkout configuration (`checkout:` block).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CheckoutConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub submodules: Option<Submodules>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sparse: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit_verification: Option<CommitVerification>,
}

impl CheckoutConfig {
    pub fn skip(mut self, skip: bool) -> Self {
        self.skip = Some(skip);
        self
    }

    pub fn depth(mut self, depth: u32) -> Self {
        self.depth = Some(depth);
        self
    }

    pub fn submodules(mut self, submodules: Submodules) -> Self {
        self.submodules = Some(submodules);
        self
    }

    pub fn sparse<I, S>(mut self, paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.sparse = paths.into_iter().map(Into::into).collect();
        self
    }

    pub fn commit_verification(mut self, mode: CommitVerification) -> Self {
        self.commit_verification = Some(mode);
        self
    }
}
