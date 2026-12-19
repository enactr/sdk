//! In-pod `ENACTR_*` environment parsing.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::Error;

/// Parsed read-only metadata injected into an action pod's environment.
#[derive(Debug, Clone)]
pub struct ActionEnv {
    pub(crate) run_id: String,
    pub(crate) run_number: i32,
    pub(crate) run_attempt: i32,
    pub(crate) run_message: String,
    pub(crate) run_url: String,
    pub(crate) action_id: String,
    pub(crate) action_key: String,
    pub(crate) label: String,
    pub(crate) flow_id: String,
    pub(crate) flow: String,
    pub(crate) flow_ref: String,
    pub(crate) flow_sha: String,
    pub(crate) workspace: Option<String>,
    pub(crate) git_ref: String,
    pub(crate) ref_name: String,
    pub(crate) ref_type: String,
    pub(crate) sha: String,
    pub(crate) commit: String,
    pub(crate) branch: String,
    pub(crate) tag: Option<String>,
    pub(crate) event_name: String,
    pub(crate) event_action: String,
    pub(crate) event_path: Option<PathBuf>,
    pub(crate) pull_request: Option<i32>,
    pub(crate) base_ref: Option<String>,
    pub(crate) head_ref: Option<String>,
    pub(crate) head_sha: Option<String>,
    pub(crate) repository: String,
    pub(crate) repository_owner: String,
    pub(crate) repository_id: String,
    pub(crate) repository_url: String,
    pub(crate) repository_ssh_url: String,
    pub(crate) actor: String,
    pub(crate) triggering_actor: String,
    pub(crate) parallel_job: Option<i32>,
    pub(crate) parallel_job_count: Option<i32>,
    pub(crate) agent_id: String,
    pub(crate) agent_name: String,
    pub(crate) trusted: bool,
    pub(crate) cache_dir: Option<PathBuf>,
    pub(crate) inputs: BTreeMap<String, String>,
    pub(crate) unblock_inputs: BTreeMap<String, String>,
    pub(crate) raw_inputs: BTreeMap<String, Value>,
    pub(crate) raw_unblock_inputs: BTreeMap<String, Value>,
}

type ParsedJsonMaps = (BTreeMap<String, String>, BTreeMap<String, Value>);

fn parse_json_maps(name: &str, raw: Option<String>) -> Result<ParsedJsonMaps, Error> {
    let Some(s) = raw.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty()) else {
        return Ok((BTreeMap::new(), BTreeMap::new()));
    };
    let val: Value = serde_json::from_str(&s)
        .map_err(|e| Error::Config(format!("invalid JSON in {name}: {e}")))?;
    let Some(obj) = val.as_object() else {
        return Err(Error::Config(format!("{name} must be a JSON object")));
    };
    let mut strings = BTreeMap::new();
    let mut raw_map = BTreeMap::new();
    for (k, v) in obj {
        let rendered = match v {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        strings.insert(k.clone(), rendered);
        raw_map.insert(k.clone(), v.clone());
    }
    Ok((strings, raw_map))
}

fn parse_opt_i32(
    name: &str,
    lookup: &impl Fn(&str) -> Option<String>,
) -> Result<Option<i32>, Error> {
    let Some(val) = lookup(name)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
    else {
        return Ok(None);
    };
    val.parse::<i32>()
        .map(Some)
        .map_err(|e| Error::Config(format!("invalid integer in {name}={val:?}: {e}")))
}

impl ActionEnv {
    /// Parses `ENACTR_*` metadata from any key/value iterable (such as `&HashMap`,
    /// `&BTreeMap`, or a slice of `(&str, &str)` pairs).
    pub fn from_map<I, K, V>(vars: I) -> Result<Self, Error>
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let map: HashMap<String, String> = vars
            .into_iter()
            .map(|(k, v)| (k.as_ref().to_owned(), v.as_ref().to_owned()))
            .collect();
        Self::from_lookup(&|k| map.get(k).cloned())
    }

    pub(crate) fn from_lookup(lookup: &impl Fn(&str) -> Option<String>) -> Result<Self, Error> {
        let non_empty = |k: &str| {
            lookup(k)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let str_or_empty = |k: &str| lookup(k).unwrap_or_default();

        let sha = non_empty("ENACTR_SHA")
            .or_else(|| non_empty("ENACTR_COMMIT"))
            .unwrap_or_default();
        let commit = non_empty("ENACTR_COMMIT").unwrap_or_else(|| sha.clone());
        let ref_name = non_empty("ENACTR_REF_NAME")
            .or_else(|| non_empty("ENACTR_BRANCH"))
            .unwrap_or_default();
        let branch = non_empty("ENACTR_BRANCH").unwrap_or_else(|| ref_name.clone());
        let pull_request = match parse_opt_i32("ENACTR_PULL_REQUEST", lookup)? {
            Some(pr) => Some(pr),
            None => parse_opt_i32("ENACTR_PR_NUMBER", lookup)?,
        };
        let trusted =
            non_empty("ENACTR_TRUSTED").is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");

        let (inputs, raw_inputs) = parse_json_maps("ENACTR_INPUTS", lookup("ENACTR_INPUTS"))?;
        let (unblock_inputs, raw_unblock_inputs) =
            parse_json_maps("ENACTR_UNBLOCK_INPUTS", lookup("ENACTR_UNBLOCK_INPUTS"))?;

        Ok(Self {
            run_id: str_or_empty("ENACTR_RUN_ID"),
            run_number: parse_opt_i32("ENACTR_RUN_NUMBER", lookup)?.unwrap_or(0),
            run_attempt: parse_opt_i32("ENACTR_RUN_ATTEMPT", lookup)?.unwrap_or(0),
            run_message: str_or_empty("ENACTR_RUN_MESSAGE"),
            run_url: str_or_empty("ENACTR_RUN_URL"),
            action_id: str_or_empty("ENACTR_ACTION_ID"),
            action_key: str_or_empty("ENACTR_ACTION_KEY"),
            label: str_or_empty("ENACTR_LABEL"),
            flow_id: str_or_empty("ENACTR_FLOW_ID"),
            flow: str_or_empty("ENACTR_FLOW"),
            flow_ref: str_or_empty("ENACTR_FLOW_REF"),
            flow_sha: str_or_empty("ENACTR_FLOW_SHA"),
            workspace: non_empty("ENACTR_WORKSPACE"),
            git_ref: str_or_empty("ENACTR_REF"),
            ref_name,
            ref_type: str_or_empty("ENACTR_REF_TYPE"),
            sha,
            commit,
            branch,
            tag: non_empty("ENACTR_TAG"),
            event_name: str_or_empty("ENACTR_EVENT_NAME"),
            event_action: str_or_empty("ENACTR_EVENT_ACTION"),
            event_path: non_empty("ENACTR_EVENT_PATH").map(PathBuf::from),
            pull_request,
            base_ref: non_empty("ENACTR_BASE_REF"),
            head_ref: non_empty("ENACTR_HEAD_REF"),
            head_sha: non_empty("ENACTR_HEAD_SHA"),
            repository: str_or_empty("ENACTR_REPOSITORY"),
            repository_owner: str_or_empty("ENACTR_REPOSITORY_OWNER"),
            repository_id: str_or_empty("ENACTR_REPOSITORY_ID"),
            repository_url: str_or_empty("ENACTR_REPOSITORY_URL"),
            repository_ssh_url: str_or_empty("ENACTR_REPOSITORY_SSH_URL"),
            actor: str_or_empty("ENACTR_ACTOR"),
            triggering_actor: str_or_empty("ENACTR_TRIGGERING_ACTOR"),
            parallel_job: parse_opt_i32("ENACTR_PARALLEL_JOB", lookup)?,
            parallel_job_count: parse_opt_i32("ENACTR_PARALLEL_JOB_COUNT", lookup)?,
            agent_id: str_or_empty("ENACTR_AGENT_ID"),
            agent_name: str_or_empty("ENACTR_AGENT_NAME"),
            trusted,
            cache_dir: non_empty("ENACTR_CACHE_DIR").map(PathBuf::from),
            inputs,
            unblock_inputs,
            raw_inputs,
            raw_unblock_inputs,
        })
    }

    /// Deserializes a typed value from `ENACTR_INPUTS` by key.
    pub fn input<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, Error> {
        let Some(val) = self.raw_inputs.get(key) else {
            return Ok(None);
        };
        serde_json::from_value(val.clone())
            .map(Some)
            .map_err(|e| Error::InvalidArgument(format!("failed to decode input {key:?}: {e}")))
    }

    /// Deserializes a typed value from `ENACTR_UNBLOCK_INPUTS` by key.
    pub fn unblock_input<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, Error> {
        let Some(val) = self.raw_unblock_inputs.get(key) else {
            return Ok(None);
        };
        serde_json::from_value(val.clone()).map(Some).map_err(|e| {
            Error::InvalidArgument(format!("failed to decode unblock input {key:?}: {e}"))
        })
    }

    /// Reads and JSON-deserializes the trigger event payload at `ENACTR_EVENT_PATH`.
    pub fn read_event<T: DeserializeOwned>(&self) -> Result<Option<T>, Error> {
        let Some(path) = &self.event_path else {
            return Ok(None);
        };
        let bytes = std::fs::read(path).map_err(|e| {
            Error::Config(format!("failed to read ENACTR_EVENT_PATH {path:?}: {e}"))
        })?;
        let parsed: T = serde_json::from_slice(&bytes)
            .map_err(|e| Error::InvalidArgument(format!("failed to parse event JSON: {e}")))?;
        Ok(Some(parsed))
    }

    pub fn run_id(&self) -> &str {
        &self.run_id
    }
    pub fn run_number(&self) -> i32 {
        self.run_number
    }
    pub fn run_attempt(&self) -> i32 {
        self.run_attempt
    }
    pub fn action_id(&self) -> &str {
        &self.action_id
    }
    pub fn action_key(&self) -> &str {
        &self.action_key
    }
    pub fn flow_id(&self) -> &str {
        &self.flow_id
    }
    pub fn flow_ref(&self) -> &str {
        &self.flow_ref
    }
    pub fn workspace(&self) -> Option<&str> {
        self.workspace.as_deref()
    }
    pub fn commit(&self) -> &str {
        &self.commit
    }
    pub fn branch(&self) -> &str {
        &self.branch
    }
    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }
    pub fn pr_number(&self) -> Option<i32> {
        self.pull_request
    }
    pub fn trusted(&self) -> bool {
        self.trusted
    }
    pub fn cache_dir(&self) -> Option<&Path> {
        self.cache_dir.as_deref()
    }
    pub fn event_path(&self) -> Option<&Path> {
        self.event_path.as_deref()
    }
    pub fn inputs(&self) -> &BTreeMap<String, String> {
        &self.inputs
    }
    pub fn unblock_inputs(&self) -> &BTreeMap<String, String> {
        &self.unblock_inputs
    }
}
