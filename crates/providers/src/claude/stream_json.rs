use super::{
    approvals,
    messages::{
        Assistant, BackgroundEnd, BackgroundStatus, Block, Decision, Delta, EndOfPrompt, EndOfTurn,
        IsError, Message, NotRun, Origin, Partial, PartialEvent, PromptEndedBy, Question, Request,
        ResultBlock, ResultContent, ResultMeta, StartupFailure, System, TurnResult, Unreadable,
        UnreadableType, User,
    },
    tools::{self, ProjectFolder},
};
use session_model::{Event, MemoryChange, Outcome, StartedBy, StepResult};
use std::sync::Arc;

const NOT_SIGNED_IN: &str =
    "Claude Code isn't signed in. Run `claude` in a terminal to sign in, then reopen Marimba.";
const UNREADABLE_APPROVAL: &str =
    "Marimba couldn't read what Claude asked to do, so it wasn't allowed.";
const UNREADABLE_REPLY: &str = "Marimba couldn't read part of this reply.";
const UNREADABLE_RESULT: &str = "Marimba couldn't read how this turn ended.";

const LOST: &str = "Claude Code no longer has this conversation. Send the message again to go on, but Claude won't remember anything above it.";

const BY_A_HOOK: &str = " by hook";
const REPEATED_REQUEST: &str = "\n\nOriginal prompt:";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Received {
    pub events: Vec<Event>,
    pub refused: Option<String>,
}

pub fn receive(line: &str, folder: &ProjectFolder) -> Received {
    let events = match serde_json::from_str(line) {
        Ok(Message::System(system)) => system.into_events(),
        Ok(Message::Assistant(assistant)) => assistant.into_events(folder),
        Ok(Message::User(user)) => user.into_events(folder),
        Ok(Message::StreamEvent(partial)) => partial.into_event().into_iter().collect(),
        Ok(Message::Result(result)) => vec![result.event()],
        Ok(Message::ControlRequest(question)) => return question.receive(folder),
        Ok(Message::ControlCancelRequest { request_id }) => vec![Event::ApprovalWithdrawn {
            id: request_id.into(),
        }],
        Ok(Message::ConversationReset) => vec![Event::MemoryChanged(MemoryChange::Cleared)],
        Ok(Message::Other) => Vec::new(),
        Err(_) => return what_was_lost(line),
    };
    Received {
        events,
        refused: None,
    }
}

fn what_was_lost(line: &str) -> Received {
    let Ok(lost) = serde_json::from_str::<Unreadable>(line) else {
        return Received::default();
    };
    let (event, refused) = match (lost.r#type, lost.parent_tool_use_id) {
        (UnreadableType::Assistant, None) => (Event::Failed(UNREADABLE_REPLY.into()), None),
        (UnreadableType::ControlRequest, _) => {
            (Event::Failed(UNREADABLE_APPROVAL.into()), lost.request_id)
        }
        (UnreadableType::Result, _) => (
            Event::TurnEnded {
                started_by: StartedBy::User,
                outcome: Outcome::Failed(UNREADABLE_RESULT.into()),
            },
            None,
        ),
        (UnreadableType::Assistant, Some(_)) | (UnreadableType::Other, _) => {
            return Received::default();
        }
    };
    Received {
        events: vec![event],
        refused,
    }
}

impl Question {
    fn receive(self, folder: &ProjectFolder) -> Received {
        match self.request {
            Request::CanUseTool(tool) => Received {
                events: vec![Event::ApprovalRequested(approvals::approval(
                    self.request_id,
                    tool,
                    folder,
                ))],
                refused: None,
            },
            Request::Other => Received {
                events: Vec::new(),
                refused: Some(self.request_id),
            },
        }
    }
}

impl System {
    fn into_events(self) -> Vec<Event> {
        match self {
            Self::Init { session_id } => session_id
                .map(|id| Event::CanResume { from: id.into() })
                .into_iter()
                .chain([Event::TurnStarted])
                .collect(),
            Self::BackgroundTasksChanged { tasks } => vec![Event::BackgroundTasks {
                running: tasks.len(),
            }],
            Self::Informational {
                content,
                prevent_continuation: true,
                prompt_submit_outcome,
            } => vec![why_it_was_stopped(
                prompt_submit_outcome,
                without_the_request(&content),
            )],
            Self::TaskNotification(end) => end.into_event().into_iter().collect(),
            Self::CompactBoundary => vec![Event::MemoryChanged(MemoryChange::Compacted)],
            Self::Informational { .. } | Self::Other => Vec::new(),
        }
    }
}

fn why_it_was_stopped(outcome: Option<EndOfPrompt>, content: &str) -> Event {
    match outcome {
        Some(EndOfPrompt {
            kind: PromptEndedBy::BlockedByHook | PromptEndedBy::StoppedByHook,
            reason,
        }) => Event::Blocked(reason.and_then(|reason| stated(&reason))),
        Some(EndOfPrompt {
            kind: PromptEndedBy::Other,
            ..
        })
        | None => match content.split_once(BY_A_HOOK) {
            Some((_, reason)) => Event::Blocked(stated(reason.trim_start_matches(':'))),
            None => Event::Failed(content.into()),
        },
    }
}

fn stated(reason: &str) -> Option<Arc<str>> {
    let reason = reason.trim();
    (!reason.is_empty()).then(|| reason.into())
}

fn without_the_request(reason: &str) -> &str {
    reason
        .split_once(REPEATED_REQUEST)
        .map_or(reason, |(reason, _)| reason)
        .trim_end()
}

impl BackgroundEnd {
    fn into_event(self) -> Option<Event> {
        let result = match self.status {
            BackgroundStatus::Completed => StepResult::Done,
            BackgroundStatus::Failed => StepResult::Failed,
            BackgroundStatus::Stopped => StepResult::Stopped,
            BackgroundStatus::Other => StepResult::Unknown,
        };
        self.tool_use_id.map(|id| Event::StepEnded {
            id: id.into(),
            result,
        })
    }
}

impl Partial {
    fn into_event(self) -> Option<Event> {
        match (self.event, self.parent_tool_use_id) {
            (
                PartialEvent::ContentBlockDelta {
                    delta: Delta::TextDelta { text },
                },
                None,
            ) => Some(Event::Writing(text)),
            (PartialEvent::ContentBlockDelta { .. } | PartialEvent::Other, _) => None,
        }
    }
}

impl User {
    fn into_events(self, folder: &ProjectFolder) -> Vec<Event> {
        let ResultContent::Blocks(blocks) = self.message.content else {
            return Vec::new();
        };
        if self.parent_tool_use_id.is_some() {
            return Vec::new();
        }
        blocks
            .into_iter()
            .filter_map(|block| match block {
                ResultBlock::ToolResult {
                    tool_use_id,
                    is_error,
                } => {
                    let id = tool_use_id.as_str().into();
                    if tools::moved_to_background(&self.tool_use_result) {
                        return Some(Event::StepMovedToBackground { id });
                    }
                    let result = match is_error {
                        Some(IsError::Known(true)) => {
                            let meta = self.tool_result_meta.iter().find(|it| it.id == tool_use_id);
                            meta.map_or(StepResult::Failed, ResultMeta::why_it_failed)
                        }
                        Some(IsError::Known(false)) | None => {
                            tools::result(&self.tool_use_result, folder)
                        }
                        Some(IsError::Unreadable(_)) => StepResult::Unknown,
                    };
                    Some(Event::StepEnded { id, result })
                }
                ResultBlock::Other => None,
            })
            .collect()
    }
}

impl ResultMeta {
    fn why_it_failed(&self) -> StepResult {
        match (&self.permission_decision, &self.non_execution_kind) {
            (Some(Decision::Reject), _) => StepResult::Denied,
            (_, Some(NotRun::UserRejected)) => StepResult::Stopped,
            (Some(Decision::Other) | None, Some(NotRun::Other) | None) => StepResult::Failed,
        }
    }
}

impl Assistant {
    fn into_events(self, folder: &ProjectFolder) -> Vec<Event> {
        let from_a_subagent = self.parent_tool_use_id.is_some();
        let repeated_in_the_result = self.error.is_some();
        if from_a_subagent || repeated_in_the_result {
            return Vec::new();
        }
        self.message
            .content
            .into_iter()
            .filter_map(|block| match block {
                Block::Text { text } if !text.trim().is_empty() => {
                    Some(Event::Replied(text.into()))
                }
                Block::ToolUse { id, name, input } => Some(Event::StepStarted {
                    id: id.into(),
                    action: tools::action(&name, &input, folder),
                }),
                Block::Text { .. } | Block::Other => None,
            })
            .collect()
    }
}

impl TurnResult {
    fn event(&self) -> Event {
        match self.startup_failure_reason {
            Some(StartupFailure::ResumeTargetNotFound) => Event::ConversationLost {
                reason: LOST.into(),
            },
            Some(StartupFailure::Other) | None => self.end_of_turn(),
        }
    }

    fn end_of_turn(&self) -> Event {
        let started_by = match (&self.user_message_uuid, &self.origin) {
            (Some(_), _) | (None, Some(Origin::Human) | None) => StartedBy::User,
            (None, Some(Origin::Other)) => StartedBy::Agent,
        };
        let outcome = match self.terminal_reason {
            Some(EndOfTurn::AbortedStreaming | EndOfTurn::AbortedTools) => Outcome::Stopped,
            Some(EndOfTurn::HookStopped) => Outcome::Blocked,
            Some(EndOfTurn::Other) | None if self.is_error => {
                Outcome::Failed(self.why_it_failed().into())
            }
            Some(EndOfTurn::Other) | None => Outcome::Finished,
        };
        Event::TurnEnded {
            started_by,
            outcome,
        }
    }

    fn why_it_failed(&self) -> String {
        if self.api_error.as_deref() == Some("no_credential") {
            return NOT_SIGNED_IN.into();
        }
        let given = match &self.result {
            Some(reason) => reason.clone(),
            None => self.errors.join("\n"),
        };
        if given.trim().is_empty() {
            "Claude Code couldn't finish this turn.".into()
        } else {
            given
        }
    }
}

#[cfg(test)]
mod tests;
