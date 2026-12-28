use super::*;
use serde_json::{Value, json};

#[test]
fn a_message_a_hook_blocks_says_why_if_the_hook_did() {
    let stopped = |content: &str, outcome: Value| {
        let mut line = json!({"type": "system", "subtype": "informational", "content": content,
            "level": "warning", "prevent_continuation": true});
        if outcome != Value::Null {
            line["prompt_submit_outcome"] = outcome;
        }
        read(&line.to_string())
    };
    let tick = "UserPromptSubmit operation blocked by hook:\n[/hooks/check.sh]: tick\n\n\nOriginal prompt: Say hi";
    for (content, outcome, reason) in [
        (
            tick,
            json!({"kind": "blocked_by_hook", "reason": "tick"}),
            Some("tick"),
        ),
        (tick, json!({"kind": "blocked_by_hook"}), None),
        (
            "Operation stopped by hook",
            json!({"kind": "stopped_by_hook"}),
            None,
        ),
        ("Operation stopped by hook", json!(null), None),
        (
            "Operation stopped by hook: Office hours only",
            json!(null),
            Some("Office hours only"),
        ),
    ] {
        let blocked = Event::Blocked(reason.map(Into::into));
        assert_eq!(stopped(content, outcome), [blocked], "{content}");
    }
    let failed = |reason: &str| [Event::Failed(reason.into())];
    assert_eq!(stopped("Not now", json!(null)), failed("Not now"));
    assert_eq!(
        stopped("Not now", json!({"kind": "no_verdict"})),
        failed("Not now")
    );
    let only_news = r#"{"type":"system","subtype":"informational","content":"PostToolUse:Bash says: formatted","level":"info"}"#;
    assert_eq!(read(only_news), []);
}

#[test]
fn a_turn_a_hook_stops_is_blocked_and_has_not_failed() {
    let line = r#"{"type":"result","subtype":"success","is_error":false,"result":"","terminal_reason":"hook_stopped"}"#;
    let blocked = Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Blocked,
    };
    assert_eq!(read(line), [blocked]);
}
