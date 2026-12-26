use super::*;
use serde_json::{Value, json};
use session_model::{Action, Work};

#[test]
fn a_session_rule_is_never_wider_than_it_has_to_be() {
    let rule = json!({"type": "addRules", "behavior": "allow", "destination": "localSettings",
        "rules": [{"toolName": "Bash", "ruleContent": "mkdir two *"}]});
    let refusing = json!({"type": "addRules", "behavior": "deny", "destination": "session",
        "rules": [{"toolName": "Bash", "ruleContent": "rm *"}]});
    let folder =
        json!({"type": "addDirectories", "directories": ["/other"], "destination": "session"});
    let all_edits = json!({"type": "setMode", "mode": "acceptEdits", "destination": "session"});
    let no_limits =
        json!({"type": "setMode", "mode": "bypassPermissions", "destination": "session"});
    let new_kind = json!({"type": "somethingNew", "level": 3});
    for (suggestions, expected) in [
        (
            json!([rule, folder, all_edits]),
            vec![Grant::Run("mkdir two *".into())],
        ),
        (json!([all_edits]), vec![Grant::ChangeFiles]),
        (
            json!([all_edits, folder]),
            vec![Grant::ChangeFiles, Grant::WorkIn("/other".into())],
        ),
        (json!([no_limits, refusing, new_kind]), vec![]),
        (json!([]), vec![]),
    ] {
        let approval = asked(
            &json!({"tool_name": "Bash", "input": {"command": "mkdir two"},
            "tool_use_id": "step", "permission_suggestions": suggestions}),
        );
        assert_eq!(approval.for_session, expected, "{suggestions}");
    }
}

#[test]
fn a_request_that_must_be_asked_every_time_offers_no_session_rule() {
    let approval = asked(
        &json!({"tool_name": "Bash", "input": {"command": "ls"}, "tool_use_id": "step",
        "suppress_always_allow_rule": true,
        "permission_suggestions": [{"type": "setMode", "mode": "acceptEdits", "destination": "session"}]}),
    );
    assert_eq!(approval.for_session, []);
}

#[test]
fn suggestions_we_cannot_read_leave_only_this_once() {
    let approval = asked(
        &json!({"tool_name": "Bash", "input": {"command": "ls"}, "tool_use_id": "step",
        "permission_suggestions": [{"type": "setMode"}]}),
    );
    assert_eq!(approval.for_session, []);
}

#[test]
fn an_approval_shows_everything_it_would_allow() {
    for (tool, input, action, details) in [
        (
            "Bash",
            json!({"command": "ls\nrm -rf /", "description": "List files"}),
            Work::Run("ls\nrm -rf /".into()),
            None,
        ),
        (
            "Edit",
            json!({"file_path": "/project/a.rs", "old_string": "a\nb", "new_string": "c"}),
            Work::Edit("a.rs".into()),
            Some("-a\n-b\n+c"),
        ),
        (
            "Edit",
            json!({"file_path": "/project/a.rs", "old_string": "a", "new_string": "", "replace_all": true}),
            Work::Edit("a.rs".into()),
            Some("Everywhere in the file:\n-a"),
        ),
        (
            "Write",
            json!({"file_path": "/elsewhere/a.rs", "content": "one\ntwo\n"}),
            Work::Write("/elsewhere/a.rs".into()),
            Some("+one\n+two"),
        ),
        (
            "Bash",
            json!({"command": "ls", "timeout": 5, "dangerouslyDisableSandbox": true}),
            Work::Run("ls".into()),
            Some("{\n  \"dangerouslyDisableSandbox\": true\n}"),
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/project/a.ipynb", "edit_mode": "delete"}),
            Work::Edit("a.ipynb".into()),
            Some("{\n  \"edit_mode\": \"delete\"\n}"),
        ),
        (
            "mcp__tracker__close",
            json!({"id": 7}),
            Work::UseTool("mcp__tracker__close".into()),
            Some("{\n  \"id\": 7\n}"),
        ),
        (
            "mcp__tracker__list",
            json!({}),
            Work::UseTool("mcp__tracker__list".into()),
            None,
        ),
    ] {
        let approval = asked(&json!({"tool_name": tool, "input": input, "tool_use_id": "step"}));
        assert_eq!(approval.action, Action::Work(action));
        assert_eq!(approval.details.as_deref(), details, "{tool}");
    }
}

#[test]
fn answers_match_what_claude_code_expects() {
    let grants = vec![
        Grant::Run("mkdir two *".into()),
        Grant::Use {
            tool: "mcp__tracker__list".into(),
            pattern: None,
        },
        Grant::ChangeFiles,
        Grant::WorkIn("/other".into()),
    ];
    for (answer, expected) in [
        (Answer::AllowOnce, json!({"behavior": "allow"})),
        (
            Answer::Deny,
            json!({"behavior": "deny", "message": "The user denied this."}),
        ),
        (
            Answer::AllowForSession(grants),
            json!({"behavior": "allow", "updatedPermissions": [
                {"type": "addRules", "behavior": "allow", "destination": "session",
                    "rules": [{"toolName": "Bash", "ruleContent": "mkdir two *"}]},
                {"type": "addRules", "behavior": "allow", "destination": "session",
                    "rules": [{"toolName": "mcp__tracker__list"}]},
                {"type": "setMode", "mode": "acceptEdits", "destination": "session"},
                {"type": "addDirectories", "directories": ["/other"], "destination": "session"},
            ]}),
        ),
    ] {
        let line = super::answer("approval", &answer);
        assert!(line.ends_with('\n'));
        assert_eq!(
            parsed(&line),
            json!({"type": "control_response", "response":
                {"subtype": "success", "request_id": "approval", "response": expected}})
        );
    }
}

#[test]
fn stopping_and_refusing_match_what_claude_code_expects() {
    assert_eq!(
        parsed(&stop_turn()),
        json!({"type": "control_request", "request_id": "stop-turn", "request": {"subtype": "interrupt"}})
    );
    assert_eq!(
        parsed(&refusal("a")),
        json!({"type": "control_response", "response": {"subtype": "error", "request_id": "a",
            "error": "This app can't answer this kind of request."}})
    );
}

fn asked(request: &Value) -> Approval {
    let request = serde_json::from_value(request.clone()).expect("the request is valid");
    approval(
        "approval".into(),
        request,
        &ProjectFolder::new("/project".into()),
    )
}

fn parsed(line: &str) -> Value {
    serde_json::from_str(line).expect("the line is valid JSON")
}
