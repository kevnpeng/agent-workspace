use std::sync::Arc;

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
    Stopped,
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
pub enum Step {
    Running(Work),
    Done(Work),
    Changed(FileChange),
    Failed(Work),
    Stopped(Work),
}

impl Step {
    pub(crate) fn end(&mut self, result: StepResult) {
        let Self::Running(work) = self else {
            return;
        };
        let work = work.clone();
        *self = match result {
            StepResult::Done => Self::Done(work),
            StepResult::Changed(change) => Self::Changed(change),
            StepResult::Failed => Self::Failed(work),
            StepResult::Stopped => Self::Stopped(work),
        };
    }
}
