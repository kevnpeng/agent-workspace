use super::*;
use session_model::{Approval, AskedBy};

#[test]
fn an_approval_is_asked_for_and_withdrawn_by_its_request() {
    let asked = read(
        r#"{"type":"control_request","request_id":"r","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"ls"},"tool_use_id":"a","agent_id":"b"}}"#,
    );
    let expected = Approval {
        id: "r".into(),
        step: "a".into(),
        asked_by: AskedBy::Subagent,
        reason: None,
        action: Action::Work(Work::Run("ls".into())),
        change: None,
        settings: vec![],
        for_session: vec![],
    };
    assert_eq!(asked, [Event::ApprovalRequested(expected)]);
    assert_eq!(
        read(r#"{"type":"control_cancel_request","request_id":"r"}"#),
        [Event::ApprovalWithdrawn { id: "r".into() }]
    );
}

#[test]
fn a_request_nobody_can_answer_is_refused() {
    let form = r#"{"type":"control_request","request_id":"r","request":{"subtype":"elicitation","mcp_server_name":"tracker"}}"#;
    let expected = Received {
        events: vec![],
        refused: Some("r".into()),
    };
    assert_eq!(receive(form, &folder()), expected);
}

#[test]
fn an_approval_we_cannot_read_is_refused_and_reported() {
    for line in [
        r#"{"type":"control_request","request_id":"r","request":{"subtype":"can_use_tool","tool_name":"Bash"}}"#,
        r#"{"type":"control_request","request_id":"r","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"echo \ud83d"},"tool_use_id":"a"}}"#,
    ] {
        let expected = Received {
            events: vec![Event::Failed(UNREADABLE_APPROVAL.into())],
            refused: Some("r".into()),
        };
        assert_eq!(receive(line, &folder()), expected, "{line}");
    }
}

#[test]
fn only_a_request_is_refused() {
    let reply = r#"{"type":"assistant","message":{"content":[{"type":"text"}]},"request_id":"r"}"#;
    assert_eq!(read(reply), [Event::Failed(UNREADABLE_REPLY.into())]);
}
