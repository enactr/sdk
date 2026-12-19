//! Public Rust SDK for Enactr (`enactr-sdk`).
//!
//! # Cargo Features
//! - `client` (default): `EnactrClient` (5 public `enactr.v1` unary services),
//!   singleflight `TokenManager`, `ActionContext` (`enactr.runtime.v1.ActionContextService`),
//!   and lazy keyset pagination streams.
//! - `flow` (default): Zero-network forward-only [`flow::Flow`] and all 11 authored
//!   action types, offline structural validation, and canonical YAML/JSON emission.
//! - `raw-proto`: Re-exports Layer 0 unary `generated::proto` and `generated::connect`
//!   bindings (public API split only) and enables `EnactrClient::raw()`.

pub mod error;

#[cfg(feature = "flow")]
pub mod flow;

#[cfg(feature = "client")]
pub mod transport;

#[cfg(feature = "client")]
pub mod client;

#[cfg(feature = "client")]
pub mod action;

#[cfg(all(feature = "client", feature = "raw-proto"))]
pub mod generated {
    #[rustfmt::skip]
    pub mod connect;
    #[rustfmt::skip]
    pub mod proto;
}

#[cfg(all(feature = "client", not(feature = "raw-proto")))]
pub(crate) mod generated {
    #[rustfmt::skip]
    pub mod connect;
    #[rustfmt::skip]
    pub mod proto;
}

pub use error::Error;

#[cfg(feature = "client")]
pub use action::{ActionContext, ActionEnv};

#[cfg(feature = "client")]
pub use client::{
    ActionGraph, ActionGraphEntry, ActionGraphEntryKind, ActionGraphFanoutKind, ActionInfo,
    Annotation, AnnotationStyle, ClientBuilder, CreateRunInput, DispatchInput, DispatchInputs,
    EnactrClient, FlowHealth, FlowInfo, FlowSort, FlowSource, FlowsClient, FlowsPage, IntoFlowYaml,
    ListFlowsOptions, ListRunsOptions, Metadata, MetadataClient, OnBlockedActionCallback,
    OnUpdateCallback, PutFlowResult, RunInfo, RunSnapshot, RunsClient, RunsPage, SecretBytes,
    SecretEvent, SecretsClient, UploadActionsResult, VariablesClient, WaitOptions, WorkspaceSecret,
    WorkspaceVariable,
};

#[cfg(all(feature = "client", feature = "raw-proto"))]
pub use client::RawClient;

#[cfg(all(feature = "client", feature = "raw-proto"))]
pub use generated::proto;
