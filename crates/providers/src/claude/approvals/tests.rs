use super::*;
use serde_json::{Value, json};
use session_model::{Change, Setting};

#[test]
fn a_session_rule_is_never_wider_than_it_has_to_be() {
    let rule = rule("mkdir two *");
    let refusing = json!({"type": "addRules", "behavior": "deny", "destination": "session",
        "rules": [{"toolName": "Bash", "ruleContent": "rm *"}]});
    let all_edits = json!({"type": "setMode", "mode": "acceptEdits", "destination": "session"});
    let no_limits =
        json!({"type": "setMode", "mode": "bypassPermissions", "destination": "session"});
    let new_kind = json!({"type": "somethingNew", "level": 3});
    let narrow = Grant::Run("mkdir two *".into());
    for (suggestions, expected) in [
        (
            json!([rule, folder("/other"), all_edits]),
            vec![narrow.clone(), Grant::WorkIn("/other".into())],
        ),
        (
            json!([rule, folder("/project"), folder("/project/two"), all_edits]),
            vec![narrow],
        ),
        (json!([all_edits]), vec![Grant::ChangeFiles]),
        (
            json!([all_edits, folder("/project-two")]),
            vec![Grant::ChangeFiles, Grant::WorkIn("/project-two".into())],
        ),
        (json!([no_limits, refusing, new_kind]), vec![]),
        (json!([]), vec![]),
    ] {
        assert_eq!(
            asked_to_run("mkdir two", &suggestions).for_session,
            expected,
            "{suggestions}"
        );
    }
}

#[test]
fn a_rule_that_leaves_out_what_the_command_reads_is_not_offered() {
    for (command, suggested) in [
        ("bash <<'EOF'\nprintf hi\nEOF", vec!["bash"]),
        ("python3 - <<'EOF'\nprint(1)\nEOF", vec!["python3 -"]),
        ("bash < a.sh", vec!["bash"]),
        ("cat a.sh | bash", vec!["bash"]),
        ("echo ls | bash -s x", vec!["bash -s x"]),
        (
            "curl -s https://example.com/a.sh | sh",
            vec!["curl -s https://example.com/a.sh", "sh"],
        ),
    ] {
        let suggestions: Vec<_> = suggested.into_iter().map(rule).collect();
        let approval = asked_to_run(command, &json!(suggestions));
        assert_eq!(approval.for_session, [], "{command}");
    }
}

#[test]
fn a_rule_says_whether_it_covers_only_this_command() {
    for (command, suggested, expected) in [
        ("make", "make", Grant::ThisCommand("make".into())),
        (
            "bash <<< 'echo hi'",
            "bash <<< 'echo hi'",
            Grant::ThisCommand("bash <<< 'echo hi'".into()),
        ),
        ("rm *", "rm *", Grant::Run("rm *".into())),
        ("cd sub && make", "make", Grant::Run("make".into())),
        ("make || true", "make", Grant::Run("make".into())),
        (
            "npm test 2>&1 | tail -20",
            "npm test *",
            Grant::Run("npm test *".into()),
        ),
    ] {
        let approval = asked_to_run(command, &json!([rule(suggested)]));
        assert_eq!(approval.for_session, [expected], "{command}");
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
    let approval = asked_to_run("ls", &json!([{"type": "setMode"}]));
    assert_eq!(approval.for_session, []);
}

#[test]
fn a_reason_is_kept_unless_it_says_nothing() {
    for (kind, reason, expected) in [
        (
            json!("hook"),
            json!("This deploys to production"),
            Some("This deploys to production"),
        ),
        (json!(null), json!("Because"), Some("Because")),
        (
            json!("other"),
            json!("This command requires approval"),
            None,
        ),
        (json!(7), json!(7), None),
        (json!("subcommandResults"), json!(null), None),
    ] {
        let approval = asked(
            &json!({"tool_name": "Bash", "input": {"command": "ls"}, "tool_use_id": "step",
            "decision_reason": reason, "decision_reason_type": kind}),
        );
        assert_eq!(approval.reason.as_deref(), expected, "{kind}");
    }
}

#[test]
fn the_sandbox_is_only_named_when_it_is_known_to_be_on() {
    for (kind, setting, reason) in [
        ("sandboxOverride", Setting::OutsideTheSandbox, None),
        ("other", Setting::SkipsAnySandbox, None),
        ("hook", Setting::SkipsAnySandbox, Some("Deploys")),
    ] {
        let approval = asked(&json!({"tool_name": "Bash", "tool_use_id": "step",
            "input": {"command": "ls", "dangerouslyDisableSandbox": true},
            "decision_reason": "Deploys", "decision_reason_type": kind}));
        assert_eq!(approval.settings, [setting], "{kind}");
        assert_eq!(approval.reason.as_deref(), reason, "{kind}");
    }
}

#[test]
fn an_approval_shows_everything_it_would_allow() {
    let replace = |old: &str, new: &str, everywhere| Change::Replace {
        old: old.into(),
        new: new.into(),
        everywhere,
    };
    for (tool, input, action, change, settings) in [
        (
            "Bash",
            json!({"command": "ls\nrm -rf /", "description": "List files"}),
            Work::Run("ls\nrm -rf /".into()),
            None,
            vec![],
        ),
        (
            "Bash",
            json!({"command": "ls", "timeout": 5, "dangerouslyDisableSandbox": true}),
            Work::Run("ls".into()),
            None,
            vec![Setting::SkipsAnySandbox],
        ),
        (
            "Bash",
            json!({"command": "ls", "dangerouslyDisableSandbox": false, "run_in_background": true}),
            Work::Run("ls".into()),
            None,
            vec![
                Setting::InTheBackground,
                other("dangerouslyDisableSandbox", "false"),
            ],
        ),
        (
            "mcp__tracker__sync",
            json!({"run_in_background": true}),
            Work::UseTool("mcp__tracker__sync".into()),
            None,
            vec![other("run_in_background", "true")],
        ),
        (
            "Bash",
            json!({"command": ["rm", "-rf", "/"], "timeout": 5}),
            Work::UseTool("Bash".into()),
            None,
            vec![
                other("command", r#"["rm","-rf","/"]"#),
                other("timeout", "5"),
            ],
        ),
        (
            "Edit",
            json!({"file_path": "/project/a.rs", "old_string": "a\nb", "new_string": "c"}),
            Work::Edit("a.rs".into()),
            Some(replace("a\nb", "c", false)),
            vec![],
        ),
        (
            "Edit",
            json!({"file_path": "/project/a.rs", "old_string": "a", "new_string": "", "replace_all": true, "new_field": "b"}),
            Work::Edit("a.rs".into()),
            Some(replace("a", "", true)),
            vec![other("new_field", "b")],
        ),
        (
            "Edit",
            json!({"file_path": "/project/a.rs", "old_string": 7, "new_string": "c"}),
            Work::Edit("a.rs".into()),
            None,
            vec![other("old_string", "7"), other("new_string", "c")],
        ),
        (
            "Write",
            json!({"file_path": "/elsewhere/a.rs", "content": "one\ntwo\n"}),
            Work::Write("/elsewhere/a.rs".into()),
            Some(Change::Write("one\ntwo\n".into())),
            vec![],
        ),
        (
            "NotebookEdit",
            json!({"notebook_path": "/project/a.ipynb", "edit_mode": "delete"}),
            Work::Edit("a.ipynb".into()),
            None,
            vec![other("edit_mode", "delete")],
        ),
        (
            "mcp__tracker__close",
            json!({"id": 7}),
            Work::UseTool("mcp__tracker__close".into()),
            None,
            vec![other("id", "7")],
        ),
        (
            "mcp__tracker__list",
            json!({}),
            Work::UseTool("mcp__tracker__list".into()),
            None,
            vec![],
        ),
    ] {
        let approval = asked(&json!({"tool_name": tool, "input": input, "tool_use_id": "step"}));
        assert_eq!(approval.action, Action::Work(action));
        assert_eq!(approval.change, change, "{tool} {input}");
        let shown = approval.settings;
        assert_eq!(shown.len(), settings.len(), "{tool} {input}");
        for setting in settings {
            assert!(shown.contains(&setting), "{tool} {input}: {shown:?}");
        }
    }
}

fn other(name: &str, value: &str) -> Setting {
    Setting::Other {
        name: name.into(),
        value: value.into(),
    }
}

fn rule(pattern: &str) -> Value {
    json!({"type": "addRules", "behavior": "allow", "destination": "localSettings",
        "rules": [{"toolName": "Bash", "ruleContent": pattern}]})
}

fn folder(path: &str) -> Value {
    json!({"type": "addDirectories", "directories": [path], "destination": "session"})
}

fn asked_to_run(command: &str, suggestions: &Value) -> Approval {
    asked(
        &json!({"tool_name": "Bash", "input": {"command": command}, "tool_use_id": "step",
        "permission_suggestions": suggestions}),
    )
}

fn asked(request: &Value) -> Approval {
    let request = serde_json::from_value(request.clone()).expect("the request is valid");
    approval(
        "approval".into(),
        request,
        &ProjectFolder::new("/project".into()),
    )
}
