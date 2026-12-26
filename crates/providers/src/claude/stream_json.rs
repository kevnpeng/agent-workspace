use super::{
    messages::{
        Assistant, BackgroundEnd, BackgroundStatus, Block, Delta, EndOfTurn, Message, Origin,
        Partial, PartialEvent, ResultBlock, ResultContent, System, TurnResult, Unreadable,
        UnreadableType, User,
    },
    tools::{self, ProjectFolder},
};
use serde::Serialize;
use session_model::{Event, MemoryChange, StartedBy, StepResult};

pub struct Reader {
    folder: ProjectFolder,
}

const NOT_SIGNED_IN: &str =
    "Claude Code isn't signed in. Run `claude` in a terminal to sign in, then reopen Marimba.";
const STOPPED_BY_A_HOOK: &str = "A hook stopped this turn.";
const UNREADABLE_REPLY: &str = "Marimba couldn't read part of this reply.";
const UNREADABLE_RESULT: &str = "Marimba couldn't read how this turn ended.";

const REPEATED_REQUEST: &str = "\n\nOriginal prompt:";

#[derive(Serialize)]
struct UserMessage<'a> {
    r#type: &'static str,
    message: UserContent<'a>,
    priority: &'static str,
    uuid: &'a str,
}

#[derive(Serialize)]
struct UserContent<'a> {
    role: &'static str,
    content: &'a str,
}

pub fn user_message(id: &str, request: &str) -> String {
    let message = UserMessage {
        r#type: "user",
        message: UserContent {
            role: "user",
            content: request,
        },
        priority: "later",
        uuid: id,
    };
    let mut line = serde_json::to_string(&message).expect("text is valid JSON");
    line.push('\n');
    line
}

impl Reader {
    pub fn new(folder: ProjectFolder) -> Self {
        Self { folder }
    }

    pub fn events(&self, line: &str) -> Vec<Event> {
        match serde_json::from_str(line) {
            Ok(Message::System(system)) => system.into_event().into_iter().collect(),
            Ok(Message::Assistant(assistant)) => assistant.into_events(&self.folder),
            Ok(Message::User(user)) => user.into_events(&self.folder),
            Ok(Message::StreamEvent(partial)) => partial.into_event().into_iter().collect(),
            Ok(Message::Result(result)) => vec![result.event()],
            Ok(Message::ConversationReset) => vec![Event::MemoryChanged(MemoryChange::Cleared)],
            Ok(Message::Other) => Vec::new(),
            Err(_) => what_was_lost(line).into_iter().collect(),
        }
    }
}

fn what_was_lost(line: &str) -> Option<Event> {
    let lost: Unreadable = serde_json::from_str(line).ok()?;
    match (lost.r#type, lost.parent_tool_use_id) {
        (UnreadableType::Assistant, None) => Some(Event::Failed(UNREADABLE_REPLY.into())),
        (UnreadableType::Result, _) => Some(Event::TurnEnded {
            started_by: StartedBy::User,
            outcome: Err(UNREADABLE_RESULT.into()),
        }),
        (UnreadableType::Assistant, Some(_)) | (UnreadableType::Other, _) => None,
    }
}

impl System {
    fn into_event(self) -> Option<Event> {
        match self {
            Self::Init => Some(Event::TurnStarted),
            Self::Informational {
                content,
                prevent_continuation: true,
            } => Some(Event::Failed(without_the_request(&content).into())),
            Self::TaskNotification(end) => end.into_event(),
            Self::CompactBoundary => Some(Event::MemoryChanged(MemoryChange::Compacted)),
            Self::Informational { .. } | Self::Other => None,
        }
    }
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
                    let is_error = is_error.unwrap_or(false);
                    let result = tools::result(is_error, &self.tool_use_result, folder)?;
                    Some(Event::StepEnded {
                        id: tool_use_id.into(),
                        result,
                    })
                }
                ResultBlock::Other => None,
            })
            .collect()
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
        let started_by = match (&self.user_message_uuid, &self.origin) {
            (Some(_), _) | (None, Some(Origin::Human) | None) => StartedBy::User,
            (None, Some(Origin::Other)) => StartedBy::Agent,
        };
        let outcome = match self.terminal_reason {
            Some(EndOfTurn::HookStopped) => Err(STOPPED_BY_A_HOOK.into()),
            Some(EndOfTurn::Other) | None if self.is_error => Err(self.why_it_failed().into()),
            Some(EndOfTurn::Other) | None => Ok(()),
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
