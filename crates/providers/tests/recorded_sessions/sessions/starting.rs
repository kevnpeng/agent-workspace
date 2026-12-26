use super::*;

const PRINT_BRACKETS: &str = r"bash -c 'echo \(one\)'";

pub fn working_with_earlier_permissions() -> Session {
    Session {
        name: "working_with_earlier_permissions",
        request: "Carry on",
        allowed: vec![
            Grant::ThisCommand(PRINT_BRACKETS.into()),
            Grant::Run("mkdir one *".into()),
            Grant::ChangeFiles,
        ],
        conversations: conversation(
            "Carry on",
            vec![
                tool("print", "Bash", json!({"command": PRINT_BRACKETS})),
                tool("folders", "Bash", json!({"command": "mkdir one two"})),
                tool(
                    "write",
                    "Write",
                    json!({"file_path": format!("{PROJECT}/notes.md"), "content": "one\n"}),
                ),
                Reply::Text("Nothing needed an answer."),
            ],
        ),
        expected: vec![
            resumable(),
            Event::TurnStarted,
            started("print", run(PRINT_BRACKETS)),
            ended("print", StepResult::Done),
            started("folders", run("mkdir one two")),
            ended("folders", StepResult::Done),
            started("write", Work::Write("notes.md".into())),
            ended("write", changed(ChangeKind::Created, 1, 0)),
            Event::Writing("Nothing needed an answer.".into()),
            Event::Replied("Nothing needed an answer.".into()),
            finished(StartedBy::User),
        ],
        ..Session::default()
    }
}

pub fn resuming_a_session() -> Session {
    Session {
        name: "resuming_a_session",
        request: "Carry on",
        resumes: Some(Earlier::Asked("Remember the ferry")),
        conversations: conversation(
            "Remember the ferry",
            vec![
                Reply::Text("I will."),
                Reply::Text("You asked about the ferry."),
            ],
        ),
        expected: vec![
            resumable(),
            Event::TurnStarted,
            Event::Writing("You asked about the ferry.".into()),
            Event::Replied("You asked about the ferry.".into()),
            finished(StartedBy::User),
        ],
        ..Session::default()
    }
}

pub fn resuming_a_lost_session() -> Session {
    Session {
        name: "resuming_a_lost_session",
        request: "Carry on",
        resumes: Some(Earlier::Lost),
        expected: vec![
            Event::ConversationLost {
                reason: "Claude Code no longer has this conversation. Send the message again to go on, but Claude won't remember anything above it.".into(),
            },
        ],
        ..Session::default()
    }
}
