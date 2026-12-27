use alloc::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Look(Target),
    Work(Work),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    File(Arc<str>),
    Pattern(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    Edit(Arc<str>),
    Write(Arc<str>),
    Run(Arc<str>),
    Delegate(Arc<str>),
    Fetch(Arc<str>),
    UseTool(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepResult {
    Done,
    Changed(FileChange),
    Failed,
    Denied,
    Stopped,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub file: Arc<str>,
    pub kind: ChangeKind,
    pub added: usize,
    pub removed: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Created,
    Edited,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub work: Work,
    pub state: StepState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepState {
    Running,
    Waiting,
    Ended(StepResult),
}
