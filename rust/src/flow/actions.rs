//! Top-level untagged [`Action`] enum plus [`CommandAction`] and [`GroupAction`].

use std::collections::BTreeMap;

use serde::Serialize;

use super::ai::AiAction;
use super::build::BuildAction;
use super::common::{MatrixConfig, StringOrList};
use super::control::{BlockAction, InputAction, TriggerAction, WaitAction};
use super::deploy::HelmAction;
use super::fields::{CommonFields, TaskActionFields, impl_common_builders, impl_task_builders};
use super::kustomize::KustomizeAction;
use super::storage::StorageRef;
use super::terraform::TerraformAction;

/// Any of the 11 Enactr authored action types.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Action {
    Command(CommandAction),
    Build(BuildAction),
    Helm(HelmAction),
    Terraform(TerraformAction),
    Kustomize(KustomizeAction),
    Ai(AiAction),
    Group(GroupAction),
    Wait(WaitAction),
    Block(BlockAction),
    Input(InputAction),
    Trigger(TriggerAction),
}

impl Action {
    /// Returns the shared [`CommonFields`] of this action.
    pub fn common(&self) -> &CommonFields {
        match self {
            Self::Command(a) => &a.task.common,
            Self::Build(a) => &a.task.common,
            Self::Helm(a) => &a.task.common,
            Self::Terraform(a) => &a.task.common,
            Self::Kustomize(a) => &a.task.common,
            Self::Ai(a) => &a.task.common,
            Self::Group(a) => &a.common,
            Self::Wait(a) => &a.common,
            Self::Block(a) => &a.common,
            Self::Input(a) => &a.common,
            Self::Trigger(a) => &a.common,
        }
    }
}

impl From<CommandAction> for Action {
    fn from(a: CommandAction) -> Self {
        Self::Command(a)
    }
}
impl From<BuildAction> for Action {
    fn from(a: BuildAction) -> Self {
        Self::Build(a)
    }
}
impl From<HelmAction> for Action {
    fn from(a: HelmAction) -> Self {
        Self::Helm(a)
    }
}
impl From<TerraformAction> for Action {
    fn from(a: TerraformAction) -> Self {
        Self::Terraform(a)
    }
}
impl From<KustomizeAction> for Action {
    fn from(a: KustomizeAction) -> Self {
        Self::Kustomize(a)
    }
}
impl From<AiAction> for Action {
    fn from(a: AiAction) -> Self {
        Self::Ai(a)
    }
}
impl From<GroupAction> for Action {
    fn from(a: GroupAction) -> Self {
        Self::Group(a)
    }
}
impl From<WaitAction> for Action {
    fn from(a: WaitAction) -> Self {
        Self::Wait(a)
    }
}
impl From<BlockAction> for Action {
    fn from(a: BlockAction) -> Self {
        Self::Block(a)
    }
}
impl From<InputAction> for Action {
    fn from(a: InputAction) -> Self {
        Self::Input(a)
    }
}
impl From<TriggerAction> for Action {
    fn from(a: TriggerAction) -> Self {
        Self::Trigger(a)
    }
}

/// Shell/container command action (`command:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandAction {
    #[serde(flatten)]
    pub task: TaskActionFields,
    pub command: StringOrList,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uses: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parallelism: Option<u32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub push: Vec<StorageRef>,
}

impl CommandAction {
    pub fn new(label: impl Into<String>, command: impl Into<StringOrList>) -> Self {
        let mut task = TaskActionFields::default();
        task.common.label = Some(label.into());
        Self {
            task,
            command: command.into(),
            uses: None,
            remote: None,
            parallelism: None,
            args: BTreeMap::new(),
            push: Vec::new(),
        }
    }

    pub fn commands<I, S>(label: impl Into<String>, commands: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self::new(
            label,
            StringOrList::Many(commands.into_iter().map(Into::into).collect()),
        )
    }

    pub fn uses(mut self, image: impl Into<String>) -> Self {
        self.uses = Some(image.into());
        self
    }

    pub fn remote(mut self, remote: impl Into<String>) -> Self {
        self.remote = Some(remote.into());
        self
    }

    pub fn parallelism(mut self, count: u32) -> Self {
        self.parallelism = Some(count);
        self
    }

    pub fn arg(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.args.insert(k.into(), v.into());
        self
    }

    pub fn push(mut self, store_ref: impl Into<StorageRef>) -> Self {
        self.push.push(store_ref.into());
        self
    }
}

impl_task_builders!(CommandAction);

/// Logical group of actions (`group:`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupAction {
    #[serde(flatten)]
    pub common: CommonFields,
    pub group: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub agents: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matrix: Option<MatrixConfig>,
    pub actions: Vec<Action>,
}

impl GroupAction {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            common: CommonFields::default(),
            group: label.into(),
            agents: BTreeMap::new(),
            matrix: None,
            actions: Vec::new(),
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, action: impl Into<Action>) -> Self {
        self.actions.push(action.into());
        self
    }

    pub fn agent(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.agents.insert(k.into(), v.into());
        self
    }

    pub fn matrix(mut self, matrix: MatrixConfig) -> Self {
        self.matrix = Some(matrix);
        self
    }
}

impl_common_builders!(GroupAction, common);
