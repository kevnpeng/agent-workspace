use crate::step::{Action, StepResult};
use std::sync::Arc;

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
    MemoryChanged(MemoryChange),
    TurnEnded {
        started_by: StartedBy,
        outcome: Result<(), Arc<str>>,
    },
    SessionEnded {
        reason: Arc<str>,
    },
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
