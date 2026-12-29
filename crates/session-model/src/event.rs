use crate::{
    approval::Approval,
    saved::AgentProcess,
    step::{Action, StepResult},
};
use alloc::{string::String, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    AgentStarted(AgentProcess),
    CanResume {
        from: Arc<str>,
    },
    BackgroundTasks {
        running: usize,
    },
    TurnStarted,
    Writing(String),
    Replied(Arc<str>),
    Blocked(Option<Arc<str>>),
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
    ConversationLost {
        reason: Arc<str>,
    },
    AgentStopped {
        reason: Arc<str>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    Stopped,
    Blocked,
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

impl Event {
    pub fn ends_the_agent(&self) -> bool {
        match self {
            Self::AgentStopped { .. } | Self::ConversationLost { .. } => true,
            Self::AgentStarted(_)
            | Self::CanResume { .. }
            | Self::BackgroundTasks { .. }
            | Self::TurnStarted
            | Self::Writing(_)
            | Self::Replied(_)
            | Self::Blocked(_)
            | Self::Failed(_)
            | Self::StepStarted { .. }
            | Self::StepEnded { .. }
            | Self::StepMovedToBackground { .. }
            | Self::ApprovalRequested(_)
            | Self::ApprovalWithdrawn { .. }
            | Self::MemoryChanged(_)
            | Self::TurnEnded { .. } => false,
        }
    }
}
