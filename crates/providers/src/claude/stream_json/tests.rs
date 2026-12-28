mod approval_requests;
mod changed_fields;
mod resuming;

use super::*;
use session_model::{Action, Work};

fn read(line: &str) -> Vec<Event> {
    let received = receive(line, &folder());
    assert_eq!(received.refused, None, "{line}");
    received.events
}

fn folder() -> ProjectFolder {
    ProjectFolder::new("/work/ferry".into())
}

#[test]
fn replies_come_from_the_text_the_main_agent_wrote() {
    for (line, expected) in [
        (
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hello"}]},"parent_tool_use_id":null}"#,
            vec![Event::Replied("Hello".into())],
        ),
        (
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"One"},{"type":"tool_use","id":"a","name":"Bash","input":{"command":"ls"}},{"type":"text","text":"Two"}]}}"#,
            vec![
                Event::Replied("One".into()),
                Event::StepStarted {
                    id: "a".into(),
                    action: Action::Work(Work::Run("ls".into())),
                },
                Event::Replied("Two".into()),
            ],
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
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn text_arrives_as_it_is_written() {
    for (line, expected) in [
        (
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Hel"}},"parent_tool_use_id":null}"#,
            vec![Event::Writing("Hel".into())],
        ),
        (
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Hm"}}}"#,
            vec![],
        ),
        (
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"parent_tool_use_id":"toolu_1"}"#,
            vec![],
        ),
        (
            r#"{"type":"stream_event","event":{"type":"message_stop"}}"#,
            vec![],
        ),
    ] {
        let events = read(line);
        assert_eq!(events, expected, "{line}");
    }
}

#[test]
fn a_step_ends_with_its_result_or_when_the_background_task_does() {
    let ended = |result| {
        vec![Event::StepEnded {
            id: "a".into(),
            result,
        }]
    };
    for (line, expected) in [
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","content":"ok"}]},"tool_use_result":{"stdout":"ok"}}"#,
            ended(StepResult::Done),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true}]},"tool_use_result":"Error: Exit code 1"}"#,
            ended(StepResult::Failed),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true}]},"tool_result_meta":[{"id":"b","non_execution_kind":"user-rejected"},{"id":"a","non_execution_kind":"permission-rule","permission_decision":{"decision":"reject","source":"user_reject"}}]}"#,
            ended(StepResult::Denied),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true}]},"tool_result_meta":[{"id":"a","non_execution_kind":"user-rejected"}]}"#,
            ended(StepResult::Stopped),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true}]},"tool_result_meta":[{"id":"a","permission_decision":{"decision":"accept","source":"user_temporary"}}]}"#,
            ended(StepResult::Failed),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":true}]},"tool_result_meta":[{"id":7}]}"#,
            ended(StepResult::Failed),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a"}]}}"#,
            ended(StepResult::Done),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a"}]},"tool_use_result":{"isAsync":true}}"#,
            vec![Event::StepMovedToBackground { id: "a".into() }],
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":"no"}]},"tool_use_result":{"isAsync":true}}"#,
            vec![Event::StepMovedToBackground { id: "a".into() }],
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a","is_error":"no"}]}}"#,
            ended(StepResult::Unknown),
        ),
        (
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a"}]},"parent_tool_use_id":"toolu_1"}"#,
            vec![],
        ),
        (
            r#"{"type":"user","message":{"content":"Continue"}}"#,
            vec![],
        ),
        (
            r#"{"type":"system","subtype":"task_notification","tool_use_id":"a","status":"completed"}"#,
            ended(StepResult::Done),
        ),
        (
            r#"{"type":"system","subtype":"task_notification","tool_use_id":"a","status":"failed"}"#,
            ended(StepResult::Failed),
        ),
        (
            r#"{"type":"system","subtype":"task_notification","tool_use_id":"a","status":"stopped"}"#,
            ended(StepResult::Stopped),
        ),
        (
            r#"{"type":"system","subtype":"task_notification","tool_use_id":"a","status":"lost"}"#,
            ended(StepResult::Unknown),
        ),
        (
            r#"{"type":"system","subtype":"task_notification","tool_use_id":"a","status":7}"#,
            ended(StepResult::Unknown),
        ),
        (
            r#"{"type":"system","subtype":"task_notification","status":"completed"}"#,
            vec![],
        ),
    ] {
        let events = read(line);
        assert_eq!(events, expected, "{line}");
    }
}

#[test]
fn losing_earlier_messages_is_a_memory_change() {
    for (line, change) in [
        (
            r#"{"type":"conversation_reset","new_conversation_id":"a","trigger":"clear","user_message_uuid":"b"}"#,
            MemoryChange::Cleared,
        ),
        (
            r#"{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"manual","pre_tokens":9}}"#,
            MemoryChange::Compacted,
        ),
    ] {
        assert_eq!(read(line), [Event::MemoryChanged(change)], "{line}");
    }
    let still_remembered = r#"{"type":"system","subtype":"status","status":null,"compact_result":"failed","compact_error":"Not enough messages to compact."}"#;
    assert_eq!(read(still_remembered), []);
}

#[test]
fn a_result_answers_the_message_it_names() {
    for (line, started_by) in [
        (
            r#"{"type":"result","is_error":false,"user_message_uuid":"a"}"#,
            StartedBy::User,
        ),
        (
            r#"{"type":"result","is_error":false,"user_message_uuid":"a","origin":{"kind":"auto-continuation"}}"#,
            StartedBy::User,
        ),
        (
            r#"{"type":"result","is_error":false,"origin":{"kind":"task-notification","runId":"a"}}"#,
            StartedBy::Agent,
        ),
        (
            r#"{"type":"result","is_error":false,"user_message_uuid":null,"origin":{"kind":"something-new"}}"#,
            StartedBy::Agent,
        ),
    ] {
        assert_eq!(read(line), [finished(started_by)], "{line}");
    }
}

#[test]
fn a_result_from_nobody_else_answers_the_message() {
    for line in [
        r#"{"type":"result","is_error":false}"#,
        r#"{"type":"result","is_error":false,"origin":{"kind":"human"}}"#,
    ] {
        assert_eq!(read(line), [finished(StartedBy::User)], "{line}");
    }
}

#[test]
fn a_message_a_hook_blocks_says_why() {
    for (line, event) in [
        (
            r#"{"type":"system","subtype":"informational","content":"UserPromptSubmit operation blocked by hook:\nTickets only please\n\n\nOriginal prompt: Say hi","level":"warning","prevent_continuation":true}"#,
            Event::Blocked("Tickets only please".into()),
        ),
        (
            r#"{"type":"system","subtype":"informational","content":"Operation stopped by hook: Office hours only","level":"warning","prevent_continuation":true}"#,
            Event::Blocked("Office hours only".into()),
        ),
        (
            r#"{"type":"system","subtype":"informational","content":"Not now","level":"warning","prevent_continuation":true}"#,
            Event::Failed("Not now".into()),
        ),
    ] {
        assert_eq!(read(line), [event], "{line}");
    }
    let only_news = r#"{"type":"system","subtype":"informational","content":"PostToolUse:Bash says: formatted","level":"info"}"#;
    assert_eq!(read(only_news), []);
}

#[test]
fn a_failure_is_told_once_with_its_reason() {
    let repeated = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Busy"}]},"error":"server_error"}"#;
    assert_eq!(read(repeated), []);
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
        (
            r#"{"type":"result","subtype":"success","is_error":false,"result":"","terminal_reason":"hook_stopped"}"#,
            STOPPED_BY_A_HOOK,
        ),
    ] {
        let started_by = StartedBy::User;
        let outcome = Outcome::Failed(reason.into());
        assert_eq!(
            read(line),
            [Event::TurnEnded {
                started_by,
                outcome
            }],
            "{line}"
        );
    }
}

#[test]
fn lines_we_do_not_need_are_skipped() {
    for line in [
        "",
        "A hook printed this",
        "{}",
        r#"{"decision":"approve"}"#,
        r#"{"type":7}"#,
        r#"{"type":"rate_limit_event","rate_limit_info":{}}"#,
        r#"{"type":"system","subtype":"hook_started"}"#,
        r#"{"type":"system","subtype":"informational"}"#,
        r#"{"type":"user","message":{"content":"half an emoji \ud83d"}}"#,
        r#"{"type":"result","is_error":fal"#,
    ] {
        assert_eq!(read(line), [], "{line}");
    }
    assert_eq!(
        read(r#"{"type":"system","subtype":"init"}"#),
        [Event::TurnStarted]
    );
}

#[test]
fn a_result_ends_the_turn_even_if_we_cannot_read_it() {
    for line in [
        r#"{"type":"result"}"#,
        r#"{"type":"result","is_error":"no"}"#,
        r#"{"type":"result","is_error":true,"result":"half an emoji \ud83d"}"#,
    ] {
        let started_by = StartedBy::User;
        let outcome = Outcome::Failed(UNREADABLE_RESULT.into());
        assert_eq!(
            read(line),
            [Event::TurnEnded {
                started_by,
                outcome
            }],
            "{line}"
        );
    }
}

#[test]
fn details_we_cannot_read_are_left_out_of_a_result() {
    assert_eq!(
        read(
            r#"{"type":"result","is_error":false,"result":[],"errors":null,"api_error":{},"terminal_reason":1,"origin":{}}"#
        ),
        [finished(StartedBy::User)]
    );
    assert_eq!(
        read(r#"{"type":"result","is_error":true,"errors":[{}],"result":"Busy"}"#),
        [Event::TurnEnded {
            started_by: StartedBy::User,
            outcome: Outcome::Failed("Busy".into()),
        }]
    );
}

#[test]
fn a_reply_we_cannot_read_is_reported() {
    for line in [
        r#"{"type":"assistant"}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text"}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"half an emoji \ud83d"}]}}"#,
    ] {
        assert_eq!(
            read(line),
            [Event::Failed(UNREADABLE_REPLY.into())],
            "{line}"
        );
    }
}

#[test]
fn a_subagents_reply_is_not_missed() {
    let line = r#"{"type":"assistant","message":{"content":[{"type":"text"}]},"parent_tool_use_id":"toolu_1"}"#;
    assert_eq!(read(line), []);
}

#[test]
fn stopping_a_turn_is_not_a_failure() {
    for reason in ["aborted_streaming", "aborted_tools"] {
        let line = format!(
            r#"{{"type":"result","subtype":"error_during_execution","is_error":true,"terminal_reason":"{reason}","errors":["[ede_diagnostic] stop_reason=null"]}}"#
        );
        assert_eq!(
            read(&line),
            [Event::TurnEnded {
                started_by: StartedBy::User,
                outcome: Outcome::Stopped
            }]
        );
    }
}

fn finished(started_by: StartedBy) -> Event {
    let outcome = Outcome::Finished;
    Event::TurnEnded {
        started_by,
        outcome,
    }
}
