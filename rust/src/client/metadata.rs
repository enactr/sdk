//! Control-plane `MetadataService` client (`client.metadata()`).

use std::sync::Arc;

use crate::error::Error;
use crate::generated::proto::enactr::v1::{
    DeleteMetadataRequest, GetMetadataRequest, ListMetadataRequest,
};

use super::ClientInner;
use super::types::{Metadata, validate_flow_ref, validate_metadata_key};

/// Client for `enactr.v1.MetadataService`.
#[derive(Clone)]
pub struct MetadataClient {
    inner: Arc<ClientInner>,
    workspace: Option<String>,
}

impl MetadataClient {
    pub(crate) fn new(inner: Arc<ClientInner>, workspace: Option<String>) -> Self {
        Self { inner, workspace }
    }

    /// Reads the latest value for `(flow_ref, key)` in `scope` (`None` = global scope).
    pub async fn get(
        &self,
        flow_ref: &str,
        key: &str,
        scope: Option<&str>,
    ) -> Result<Metadata, Error> {
        validate_flow_ref(flow_ref)?;
        validate_metadata_key(key)?;
        let req = GetMetadataRequest {
            flow_ref: flow_ref.to_owned(),
            key: key.to_owned(),
            scope: scope.map(str::to_owned),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner
                    .metadata
                    .get_metadata_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.metadata
            .into_option()
            .map(Metadata::from)
            .ok_or_else(|| Error::NotFound(format!("metadata key {key:?} not found")))
    }

    /// Lists all metadata keys for `flow_ref` in `scope` (`None` = global scope).
    pub async fn list(&self, flow_ref: &str, scope: Option<&str>) -> Result<Vec<Metadata>, Error> {
        validate_flow_ref(flow_ref)?;
        let req = ListMetadataRequest {
            flow_ref: flow_ref.to_owned(),
            scope: scope.map(str::to_owned),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner
                    .metadata
                    .list_metadata_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(resp.metadata.into_iter().map(Metadata::from).collect())
    }

    /// Deletes a metadata key from `flow_ref` in `scope` (`None` = global scope).
    pub async fn delete(
        &self,
        flow_ref: &str,
        key: &str,
        scope: Option<&str>,
    ) -> Result<(), Error> {
        validate_flow_ref(flow_ref)?;
        validate_metadata_key(key)?;
        let req = DeleteMetadataRequest {
            flow_ref: flow_ref.to_owned(),
            key: key.to_owned(),
            scope: scope.map(str::to_owned),
            ..Default::default()
        };
        let _ = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner
                    .metadata
                    .delete_metadata_with_options(req.clone(), opts)
            })
            .await?;
        Ok(())
    }
}
