use serde::{
    Deserialize, Deserializer, Serialize,
    de::{DeserializeOwned, IgnoredAny},
};
use serde_json::Value;
use session_model::{Event, StartedBy};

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

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Message {
    System(System),
    Assistant(Assistant),
    Result(TurnResult),
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
enum System {
    Init,
    Informational {
        content: String,
        #[serde(default)]
        prevent_continuation: bool,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Assistant {
    message: AssistantContent,
    error: Option<IgnoredAny>,
    parent_tool_use_id: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct AssistantContent {
    content: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct TurnResult {
    is_error: bool,
    #[serde(default, deserialize_with = "if_readable")]
    result: Option<String>,
    #[serde(default, deserialize_with = "if_readable")]
    errors: Vec<String>,
    #[serde(default, deserialize_with = "if_readable")]
    api_error: Option<String>,
    #[serde(default, deserialize_with = "if_readable")]
    terminal_reason: Option<EndOfTurn>,
    #[serde(default, deserialize_with = "if_readable")]
    origin: Option<Origin>,
    user_message_uuid: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum EndOfTurn {
    HookStopped,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Origin {
    Human,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Unreadable {
    r#type: UnreadableType,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum UnreadableType {
    Assistant,
    Result,
    #[serde(other)]
    Other,
}

fn if_readable<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(
    detail: D,
) -> Result<T, D::Error> {
    Ok(T::deserialize(Value::deserialize(detail)?).unwrap_or_default())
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

pub fn events(line: &str) -> Vec<Event> {
    match serde_json::from_str(line) {
        Ok(Message::System(System::Init)) => vec![Event::TurnStarted],
        Ok(Message::System(System::Informational {
            content,
            prevent_continuation: true,
        })) => vec![Event::Failed(without_the_request(&content).into())],
        Ok(Message::Assistant(assistant)) => assistant.into_events(),
        Ok(Message::Result(result)) => vec![result.event()],
        Ok(Message::System(System::Informational { .. } | System::Other) | Message::Other) => {
            Vec::new()
        }
        Err(_) => what_was_lost(line).into_iter().collect(),
    }
}

fn what_was_lost(line: &str) -> Option<Event> {
    let Unreadable { r#type } = serde_json::from_str(line).ok()?;
    match r#type {
        UnreadableType::Assistant => Some(Event::Failed(UNREADABLE_REPLY.into())),
        UnreadableType::Result => Some(Event::TurnEnded {
            started_by: StartedBy::User,
            outcome: Err(UNREADABLE_RESULT.into()),
        }),
        UnreadableType::Other => None,
    }
}

fn without_the_request(reason: &str) -> &str {
    reason
        .split_once(REPEATED_REQUEST)
        .map_or(reason, |(reason, _)| reason)
        .trim_end()
}

impl Assistant {
    fn into_events(self) -> Vec<Event> {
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
