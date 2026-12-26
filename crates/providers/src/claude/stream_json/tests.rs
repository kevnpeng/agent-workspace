use super::*;

#[test]
fn a_request_is_one_line_and_waits_for_its_own_turn() {
    assert_eq!(
        user_message("an-id", "say \"hi\"\nthen stop"),
        concat!(
            r#"{"type":"user","message":{"role":"user","content":"say \"hi\"\nthen stop"},"priority":"later","uuid":"an-id"}"#,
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
        assert_eq!(events(line), expected, "{line}");
    }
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
        assert_eq!(events(line), [finished(started_by)], "{line}");
    }
}

#[test]
fn a_result_from_nobody_else_answers_the_message() {
    for line in [
        r#"{"type":"result","is_error":false}"#,
        r#"{"type":"result","is_error":false,"origin":{"kind":"human"}}"#,
    ] {
        assert_eq!(events(line), [finished(StartedBy::User)], "{line}");
    }
}

#[test]
fn a_message_a_hook_blocks_says_why() {
    for (line, reason) in [
        (
            r#"{"type":"system","subtype":"informational","content":"UserPromptSubmit operation blocked by hook:\nTickets only please\n\n\nOriginal prompt: Say hi","level":"warning","prevent_continuation":true}"#,
            "UserPromptSubmit operation blocked by hook:\nTickets only please",
        ),
        (
            r#"{"type":"system","subtype":"informational","content":"Operation stopped by hook: Office hours only","level":"warning","prevent_continuation":true}"#,
            "Operation stopped by hook: Office hours only",
        ),
    ] {
        assert_eq!(events(line), [Event::Failed(reason.into())], "{line}");
    }
    let only_news = r#"{"type":"system","subtype":"informational","content":"PostToolUse:Bash says: formatted","level":"info"}"#;
    assert_eq!(events(only_news), []);
}

#[test]
fn a_failure_is_told_once_with_its_reason() {
    let repeated = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Busy"}]},"error":"server_error"}"#;
    assert_eq!(events(repeated), []);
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
        let outcome = Err(reason.into());
        assert_eq!(
            events(line),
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
        assert_eq!(events(line), [], "{line}");
    }
    assert_eq!(
        events(r#"{"type":"system","subtype":"init"}"#),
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
        let outcome = Err(UNREADABLE_RESULT.into());
        assert_eq!(
            events(line),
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
        events(
            r#"{"type":"result","is_error":false,"result":[],"errors":null,"api_error":{},"terminal_reason":1,"origin":{}}"#
        ),
        [finished(StartedBy::User)]
    );
    assert_eq!(
        events(r#"{"type":"result","is_error":true,"errors":[{}],"result":"Busy"}"#),
        [Event::TurnEnded {
            started_by: StartedBy::User,
            outcome: Err("Busy".into()),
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
            events(line),
            [Event::Failed(UNREADABLE_REPLY.into())],
            "{line}"
        );
    }
}

fn finished(started_by: StartedBy) -> Event {
    let outcome = Ok(());
    Event::TurnEnded {
        started_by,
        outcome,
    }
}
