use crate::{
    approval::Approval,
    step::{Action, StepResult},
};
use alloc::{string::String, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    TurnStarted,
    Writing(String),
    Replied(Arc<str>),
    Failed(Arc<str>),
    StepStarted {
        id: Arc<str>,
        action: Action,
    },
    StepEnded {
        id: Arc<str>,
        result: StepResult,
    },
    StepMovedToBackground {
        id: Arc<str>,
    },
    ApprovalRequested(Approval),
    ApprovalWithdrawn {
        id: Arc<str>,
    },
    MemoryChanged(MemoryChange),
    TurnEnded {
        started_by: StartedBy,
        outcome: Outcome,
    },
    SessionEnded {
        reason: Arc<str>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    Stopped,
    Failed(Arc<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryChange {
    Cleared,
    Compacted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartedBy {
    User,
    Agent,
}
