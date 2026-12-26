use super::*;

#[test]
fn each_turn_says_where_to_resume_from() {
    assert_eq!(
        read(r#"{"type":"system","subtype":"init","session_id":"claude-1"}"#),
        [
            Event::CanResume {
                from: "claude-1".into()
            },
            Event::TurnStarted
        ]
    );
    for line in [
        r#"{"type":"system","subtype":"init"}"#,
        r#"{"type":"system","subtype":"init","session_id":7}"#,
    ] {
        assert_eq!(read(line), [Event::TurnStarted], "{line}");
    }
}

#[test]
fn background_tasks_are_counted_until_none_are_left() {
    for (tasks, running) in [(r#"[{"task_id":"a"},{"task_id":"b"}]"#, 2), ("[]", 0)] {
        let line =
            format!(r#"{{"type":"system","subtype":"background_tasks_changed","tasks":{tasks}}}"#);
        assert_eq!(read(&line), [Event::BackgroundTasks { running }]);
    }
}

#[test]
fn a_conversation_claude_code_lost_is_not_resumed_again() {
    let line = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"startup_failure_reason":"resume_target_not_found","errors":["No conversation found with session ID: 1111"]}"#;
    let [Event::ConversationLost { reason }] = &read(line)[..] else {
        panic!("{:?}", read(line));
    };
    assert!(reason.contains("Send the message again"), "{reason}");
}
