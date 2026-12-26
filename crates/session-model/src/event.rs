use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    TurnStarted,
    Replied(Arc<str>),
    Failed(Arc<str>),
    TurnEnded {
        started_by: StartedBy,
        outcome: Result<(), Arc<str>>,
    },
    SessionEnded {
        reason: Arc<str>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartedBy {
    User,
    Agent,
}
