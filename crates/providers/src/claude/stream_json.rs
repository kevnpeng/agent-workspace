use serde::{Deserialize, Serialize};
use session_model::{Event, StartedBy};

const NOT_SIGNED_IN: &str =
    "Claude Code isn't signed in. Run `claude` in a terminal to sign in, then reopen Marimba.";

#[derive(Serialize)]
struct UserMessage<'a> {
    r#type: &'static str,
    message: UserContent<'a>,
    priority: &'static str,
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
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Assistant {
    message: AssistantContent,
    error: Option<String>,
    parent_tool_use_id: Option<String>,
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
    result: Option<String>,
    #[serde(default)]
    errors: Vec<String>,
    api_error: Option<String>,
    origin: Option<Origin>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Origin {
    Channel,
    Peer,
    TaskNotification,
    #[serde(other)]
    Other,
}

pub fn user_message(request: &str) -> String {
    let message = UserMessage {
        r#type: "user",
        message: UserContent {
            role: "user",
            content: request,
        },
        priority: "later",
    };
    let mut line = serde_json::to_string(&message).expect("text is valid JSON");
    line.push('\n');
    line
}

pub fn events(line: &str) -> serde_json::Result<Vec<Event>> {
    if !line.starts_with('{') {
        return Ok(Vec::new());
    }
    Ok(match serde_json::from_str(line)? {
        Message::System(System::Init) => vec![Event::TurnStarted],
        Message::Assistant(assistant) => assistant.into_events(),
        Message::Result(result) => vec![result.event()],
        Message::System(System::Other) | Message::Other => Vec::new(),
    })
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
        let started_by = match self.origin {
            Some(Origin::Channel | Origin::Peer | Origin::TaskNotification) => StartedBy::Agent,
            Some(Origin::Other) | None => StartedBy::User,
        };
        let outcome = if self.is_error {
            Err(self.why_it_failed().into())
        } else {
            Ok(())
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
mod tests {
    use super::*;

    #[test]
    fn a_request_is_one_line_and_waits_for_its_own_turn() {
        assert_eq!(
            user_message("say \"hi\"\nthen stop"),
            concat!(
                r#"{"type":"user","message":{"role":"user","content":"say \"hi\"\nthen stop"},"priority":"later"}"#,
                "\n"
            )
        );
    }

    #[test]
    fn replies_come_from_the_text_the_main_agent_wrote() {
        for (line, expected) in [
            (
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hello"}]},"parent_tool_use_id":null}"#,
                vec![Event::Replied("Hello".into())],
            ),
            (
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"One"},{"type":"tool_use","id":"a","name":"Bash","input":{}},{"type":"text","text":"Two"}]}}"#,
                vec![Event::Replied("One".into()), Event::Replied("Two".into())],
            ),
            (
                r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""},{"type":"text","text":" \n"}]}}"#,
                vec![],
            ),
            (
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Found it"}]},"parent_tool_use_id":"toolu_1"}"#,
                vec![],
            ),
        ] {
            assert_eq!(events(line).expect("the line is valid"), expected, "{line}");
        }
    }

    #[test]
    fn a_result_ends_the_turn_that_asked_for_it() {
        for (line, started_by) in [
            (r#"{"type":"result","is_error":false}"#, StartedBy::User),
            (
                r#"{"type":"result","is_error":false,"origin":{"kind":"human"}}"#,
                StartedBy::User,
            ),
            (
                r#"{"type":"result","is_error":false,"origin":{"kind":"something-new"}}"#,
                StartedBy::User,
            ),
            (
                r#"{"type":"result","is_error":false,"origin":{"kind":"task-notification","runId":"a"}}"#,
                StartedBy::Agent,
            ),
        ] {
            let outcome = Ok(());
            assert_eq!(
                events(line).expect("the line is valid"),
                [Event::TurnEnded {
                    started_by,
                    outcome
                }],
                "{line}"
            );
        }
    }

    #[test]
    fn a_failure_is_told_once_with_its_reason() {
        let repeated = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Busy"}]},"error":"server_error"}"#;
        assert_eq!(events(repeated).expect("the line is valid"), []);
        for (line, reason) in [
            (
                r#"{"type":"result","subtype":"success","is_error":true,"result":"Busy"}"#,
                "Busy",
            ),
            (
                r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["One","Two"]}"#,
                "One\nTwo",
            ),
            (
                r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":[]}"#,
                "Claude Code couldn't finish this turn.",
            ),
            (
                r#"{"type":"result","subtype":"success","is_error":true,"api_error":"no_credential","result":"Not logged in"}"#,
                NOT_SIGNED_IN,
            ),
        ] {
            let started_by = StartedBy::User;
            let outcome = Err(reason.into());
            assert_eq!(
                events(line).expect("the line is valid"),
                [Event::TurnEnded {
                    started_by,
                    outcome
                }],
                "{line}"
            );
        }
    }

    #[test]
    fn only_a_message_we_rely_on_has_to_be_readable() {
        for line in [
            "",
            "A hook printed this",
            r#"{"type":"rate_limit_event","rate_limit_info":{}}"#,
            r#"{"type":"system","subtype":"hook_started"}"#,
        ] {
            assert_eq!(events(line).expect("the line is skipped"), [], "{line}");
        }
        assert_eq!(
            events(r#"{"type":"system","subtype":"init"}"#).expect("the line is valid"),
            [Event::TurnStarted]
        );
        for line in [r#"{"type":"result"}"#, r#"{"type":"assistant","#] {
            assert!(events(line).is_err(), "{line}");
        }
    }
}
