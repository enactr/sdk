//! Control-plane `VariableService` client (`client.variables()`).

use std::sync::Arc;

use crate::error::Error;
use crate::generated::proto::enactr::v1::{
    DeleteVariableRequest, GetVariableRequest, ListVariablesRequest, PutVariableRequest,
};

use super::ClientInner;
use super::types::{WorkspaceVariable, validate_non_empty, validate_variable_value};

/// Client for `enactr.v1.VariableService`.
#[derive(Clone)]
pub struct VariablesClient {
    inner: Arc<ClientInner>,
    workspace: Option<String>,
}

impl VariablesClient {
    pub(crate) fn new(inner: Arc<ClientInner>, workspace: Option<String>) -> Self {
        Self { inner, workspace }
    }

    /// Creates or replaces a plaintext workspace variable (`<= 64 KiB`).
    pub async fn put(&self, name: &str, value: &str) -> Result<WorkspaceVariable, Error> {
        validate_non_empty("variable name", name)?;
        validate_variable_value(value)?;
        let req = PutVariableRequest {
            name: name.to_owned(),
            value: value.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner
                    .variable
                    .put_variable_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.variable
            .into_option()
            .map(WorkspaceVariable::from)
            .ok_or_else(|| {
                Error::NotFound(format!("PutVariable returned no variable for {name:?}"))
            })
    }

    /// Reads a single plaintext workspace variable by name.
    pub async fn get(&self, name: &str) -> Result<WorkspaceVariable, Error> {
        validate_non_empty("variable name", name)?;
        let req = GetVariableRequest {
            name: name.to_owned(),
            ..Default::default()
        };
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner
                    .variable
                    .get_variable_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        resp.variable
            .into_option()
            .map(WorkspaceVariable::from)
            .ok_or_else(|| Error::NotFound(format!("variable {name:?} not found")))
    }

    /// Lists all plaintext workspace variables.
    pub async fn list(&self) -> Result<Vec<WorkspaceVariable>, Error> {
        let req = ListVariablesRequest::default();
        let resp = self
            .inner
            .tokens
            .call_read(self.workspace.as_deref(), |opts| {
                self.inner
                    .variable
                    .list_variables_with_options(req.clone(), opts)
            })
            .await?
            .into_owned();
        Ok(resp
            .variables
            .into_iter()
            .map(WorkspaceVariable::from)
            .collect())
    }

    /// Deletes a workspace variable by name.
    pub async fn delete(&self, name: &str) -> Result<(), Error> {
        validate_non_empty("variable name", name)?;
        let req = DeleteVariableRequest {
            name: name.to_owned(),
            ..Default::default()
        };
        let _ = self
            .inner
            .tokens
            .call_mutation(self.workspace.as_deref(), |opts| {
                self.inner
                    .variable
                    .delete_variable_with_options(req.clone(), opts)
            })
            .await?;
        Ok(())
    }
}
