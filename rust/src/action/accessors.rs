//! Read-only `ENACTR_*` metadata accessors on [`ActionContext`].

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::de::DeserializeOwned;

use crate::error::Error;

use super::{ActionContext, ActionEnv};

impl fmt::Debug for ActionContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActionContext")
            .field("server_url", &self.server_url)
            .field("action_token", &self.action_token)
            .field("run_id", &self.env.run_id)
            .field("action_id", &self.env.action_id)
            .field("action_key", &self.env.action_key)
            .field("flow_ref", &self.env.flow_ref)
            .finish()
    }
}

impl ActionContext {
    /// Returns the normalized Enactr server URL.
    pub fn server_url(&self) -> &str {
        &self.server_url
    }

    /// Returns the parsed [`ActionEnv`] metadata.
    pub fn env(&self) -> &ActionEnv {
        &self.env
    }

    pub fn run_id(&self) -> &str {
        &self.env.run_id
    }
    pub fn run_number(&self) -> i32 {
        self.env.run_number
    }
    pub fn run_attempt(&self) -> i32 {
        self.env.run_attempt
    }
    pub fn run_message(&self) -> &str {
        &self.env.run_message
    }
    pub fn run_url(&self) -> &str {
        &self.env.run_url
    }
    pub fn action_id(&self) -> &str {
        &self.env.action_id
    }
    pub fn action_key(&self) -> &str {
        &self.env.action_key
    }
    pub fn label(&self) -> &str {
        &self.env.label
    }
    pub fn flow_id(&self) -> &str {
        &self.env.flow_id
    }
    pub fn flow(&self) -> &str {
        &self.env.flow
    }
    /// Note: GitHub-Actions format for git runs (`owner/repo/.enactr/flows/x.yaml@ref`),
    /// not `github://...`. Pass `""` to `get_flow_metadata`/`list_flow_metadata` for own-flow reads.
    pub fn flow_ref(&self) -> &str {
        &self.env.flow_ref
    }
    pub fn flow_sha(&self) -> &str {
        &self.env.flow_sha
    }
    pub fn workspace(&self) -> Option<&str> {
        self.env.workspace.as_deref()
    }
    pub fn git_ref(&self) -> &str {
        &self.env.git_ref
    }
    pub fn ref_name(&self) -> &str {
        &self.env.ref_name
    }
    pub fn ref_type(&self) -> &str {
        &self.env.ref_type
    }
    pub fn sha(&self) -> &str {
        &self.env.sha
    }
    pub fn commit(&self) -> &str {
        &self.env.commit
    }
    pub fn branch(&self) -> &str {
        &self.env.branch
    }
    pub fn tag(&self) -> Option<&str> {
        self.env.tag.as_deref()
    }
    pub fn event_name(&self) -> &str {
        &self.env.event_name
    }
    pub fn event_action(&self) -> &str {
        &self.env.event_action
    }
    pub fn event_path(&self) -> Option<&Path> {
        self.env.event_path()
    }
    pub fn pull_request(&self) -> Option<i32> {
        self.env.pull_request
    }
    pub fn pr_number(&self) -> Option<i32> {
        self.env.pull_request
    }
    pub fn base_ref(&self) -> Option<&str> {
        self.env.base_ref.as_deref()
    }
    pub fn head_ref(&self) -> Option<&str> {
        self.env.head_ref.as_deref()
    }
    pub fn head_sha(&self) -> Option<&str> {
        self.env.head_sha.as_deref()
    }
    pub fn repository(&self) -> &str {
        &self.env.repository
    }
    pub fn repository_owner(&self) -> &str {
        &self.env.repository_owner
    }
    pub fn repository_id(&self) -> &str {
        &self.env.repository_id
    }
    pub fn repository_url(&self) -> &str {
        &self.env.repository_url
    }
    pub fn repository_ssh_url(&self) -> &str {
        &self.env.repository_ssh_url
    }
    pub fn actor(&self) -> &str {
        &self.env.actor
    }
    pub fn triggering_actor(&self) -> &str {
        &self.env.triggering_actor
    }
    pub fn parallel_job(&self) -> Option<i32> {
        self.env.parallel_job
    }
    pub fn parallel_job_count(&self) -> Option<i32> {
        self.env.parallel_job_count
    }
    pub fn agent_id(&self) -> &str {
        &self.env.agent_id
    }
    pub fn agent_name(&self) -> &str {
        &self.env.agent_name
    }
    pub fn trusted(&self) -> bool {
        self.env.trusted
    }
    pub fn cache_dir(&self) -> Option<&Path> {
        self.env.cache_dir.as_deref()
    }
    pub fn inputs(&self) -> &BTreeMap<String, String> {
        &self.env.inputs
    }
    pub fn unblock_inputs(&self) -> &BTreeMap<String, String> {
        &self.env.unblock_inputs
    }

    /// Deserializes a typed value from `ENACTR_INPUTS` by key.
    pub fn input<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, Error> {
        self.env.input(key)
    }

    /// Deserializes a typed value from `ENACTR_UNBLOCK_INPUTS` by key.
    pub fn unblock_input<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, Error> {
        self.env.unblock_input(key)
    }

    /// Reads and JSON-deserializes the trigger event payload at `ENACTR_EVENT_PATH`.
    /// Returns `Ok(None)` when `ENACTR_EVENT_PATH` is not set.
    pub fn read_event<T: DeserializeOwned>(&self) -> Result<Option<T>, Error> {
        self.env.read_event()
    }
}
