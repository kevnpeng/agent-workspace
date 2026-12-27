mod starting;

use crate::{
    cleaning::NO_ID,
    player::{Cue, Earlier, Response, Session},
    scripted_api::{Conversation, PROJECT, Reply},
};
use serde_json::{Value, json};
use session_model::{
    Action, Answer, Approval, AskedBy, Change, ChangeKind, Event, FileChange, Grant, Outcome,
    Setting, StartedBy, StepResult, Target, Work,
};

const SERVE: &str = "touch serving; sleep 60";
const BUILD: &str = "sh -c 'until [ -e go ]; do sleep 0.05; done; exit 4'";

pub fn all() -> Vec<Session> {
    vec![
        changing_files(),
        running_commands(),
        stopping_a_reply(),
        stopping_at_a_question(),
        stopping_a_command(),
        working_in_the_background(),
        asking_a_subagent(),
        starting::working_with_earlier_permissions(),
        starting::resuming_a_session(),
        starting::resuming_a_lost_session(),
    ]
}

fn changing_files() -> Session {
    let file = format!("{PROJECT}/notes.md");
    Session {
        name: "changing_files",
        request: "Change files",
        conversations: conversation(
            "Change files",
            vec![
                tool(
                    "write",
                    "Write",
                    json!({"file_path": file, "content": "one\ntwo\n"}),
                ),
                tool("read", "Read", json!({"file_path": file})),
                tool(
                    "edit",
                    "Edit",
                    json!({"file_path": file, "old_string": "two", "new_string": "three\nfour"}),
                ),
                Reply::Text("The notes are ready."),
            ],
        ),
        responses: vec![(
            Cue::Asked("write"),
            Response::Answer(Answer::AllowForSession),
        )],
        expected: vec![
            resumable(),
            Event::TurnStarted,
            started("write", Work::Write("notes.md".into())),
            Event::ApprovalRequested(Approval {
                change: Some(Change::Write("one\ntwo\n".into())),
                ..approval("write", Work::Write("notes.md".into()), Grant::ChangeFiles)
            }),
            ended("write", changed(ChangeKind::Created, 2, 0)),
            Event::StepStarted {
                id: "read".into(),
                action: Action::Look(Target::File("notes.md".into())),
            },
            ended("read", StepResult::Done),
            started("edit", Work::Edit("notes.md".into())),
            ended("edit", changed(ChangeKind::Edited, 2, 1)),
            Event::Writing("The notes are ready.".into()),
            Event::Replied("The notes are ready.".into()),
            finished(StartedBy::User),
        ],
        ..Session::default()
    }
}

fn running_commands() -> Session {
    let call = |id, command: &str| tool(id, "Bash", json!({"command": command}));
    Session {
        name: "running_commands",
        request: "Run commands",
        conversations: conversation(
            "Run commands",
            vec![
                call("allowed", "touch one"),
                call("covered", "touch one two"),
                call("denied", "mkdir three"),
                call("failed", "bash -c 'exit 3'"),
                Reply::Text("One command failed."),
            ],
        ),
        responses: vec![
            (
                Cue::Asked("allowed"),
                Response::Answer(Answer::AllowForSession),
            ),
            (Cue::Asked("denied"), Response::Answer(Answer::Deny)),
            (Cue::Asked("failed"), Response::Answer(Answer::AllowOnce)),
        ],
        expected: vec![
            resumable(),
            Event::TurnStarted,
            started("allowed", run("touch one")),
            asked(
                "allowed",
                run("touch one"),
                Grant::Run("touch one *".into()),
            ),
            ended("allowed", StepResult::Done),
            started("covered", run("touch one two")),
            ended("covered", StepResult::Done),
            started("denied", run("mkdir three")),
            asked(
                "denied",
                run("mkdir three"),
                Grant::Run("mkdir three *".into()),
            ),
            ended("denied", StepResult::Denied),
            started("failed", run("bash -c 'exit 3'")),
            asked(
                "failed",
                run("bash -c 'exit 3'"),
                Grant::ThisCommand("bash -c 'exit 3'".into()),
            ),
            ended("failed", StepResult::Failed),
            Event::Writing("One command failed.".into()),
            Event::Replied("One command failed.".into()),
            finished(StartedBy::User),
        ],
        ..Session::default()
    }
}

fn stopping_a_reply() -> Session {
    Session {
        name: "stopping_a_reply",
        request: "Tell a story",
        conversations: conversation(
            "Tell a story",
            vec![Reply::TextThenSilence("Once upon a time")],
        ),
        responses: vec![(Cue::Writing, Response::StopTurn)],
        expected: vec![
            resumable(),
            Event::TurnStarted,
            Event::Writing("Once upon a time".into()),
            Event::Replied("Once upon a time".into()),
            stopped(),
        ],
        ..Session::default()
    }
}

fn stopping_at_a_question() -> Session {
    Session {
        name: "stopping_at_a_question",
        request: "Make a folder",
        conversations: conversation(
            "Make a folder",
            vec![tool("folder", "Bash", json!({"command": "mkdir one"}))],
        ),
        responses: vec![(Cue::Asked("folder"), Response::StopTurn)],
        expected: vec![
            resumable(),
            Event::TurnStarted,
            started("folder", run("mkdir one")),
            asked("folder", run("mkdir one"), Grant::Run("mkdir one *".into())),
            Event::ApprovalWithdrawn { id: NO_ID.into() },
            ended("folder", StepResult::Stopped),
            stopped(),
        ],
        ..Session::default()
    }
}

fn stopping_a_command() -> Session {
    Session {
        name: "stopping_a_command",
        request: "Serve the site",
        conversations: conversation(
            "Serve the site",
            vec![tool("serve", "Bash", json!({"command": SERVE}))],
        ),
        responses: vec![
            (Cue::Asked("serve"), Response::Answer(Answer::AllowOnce)),
            (
                Cue::Asked("serve"),
                Response::StopTurnOnceCreated("serving"),
            ),
        ],
        expected: vec![
            resumable(),
            Event::TurnStarted,
            started("serve", run(SERVE)),
            asked("serve", run(SERVE), Grant::ThisCommand(SERVE.into())),
            ended("serve", StepResult::Stopped),
            stopped(),
        ],
        ..Session::default()
    }
}

fn working_in_the_background() -> Session {
    Session {
        name: "working_in_the_background",
        request: "Build in the background",
        conversations: conversation(
            "Build in the background",
            vec![
                tool(
                    "build",
                    "Bash",
                    json!({"command": BUILD, "run_in_background": true}),
                ),
                Reply::Text("The build is running."),
                Reply::Text("The build failed."),
            ],
        ),
        responses: vec![
            (Cue::Asked("build"), Response::Answer(Answer::AllowOnce)),
            (Cue::TurnEnded, Response::CreateFile("go")),
        ],
        expected: vec![
            resumable(),
            Event::TurnStarted,
            started("build", run(BUILD)),
            Event::ApprovalRequested(Approval {
                settings: vec![Setting {
                    name: "run_in_background".into(),
                    value: "true".into(),
                }],
                ..approval("build", run(BUILD), Grant::ThisCommand(BUILD.into()))
            }),
            Event::BackgroundTasks { running: 1 },
            Event::StepMovedToBackground { id: "build".into() },
            Event::Writing("The build is running.".into()),
            Event::Replied("The build is running.".into()),
            finished(StartedBy::User),
            ended("build", StepResult::Failed),
            Event::BackgroundTasks { running: 0 },
            resumable(),
            Event::TurnStarted,
            Event::Writing("The build failed.".into()),
            Event::Replied("The build failed.".into()),
            finished(StartedBy::Agent),
        ],
        ..Session::default()
    }
}

fn asking_a_subagent() -> Session {
    let mut conversations = conversation(
        "Ask a subagent",
        vec![
            tool(
                "agent",
                "Agent",
                json!({"description": "Make a folder", "prompt": "You are the subagent", "subagent_type": "general-purpose", "run_in_background": false}),
            ),
            Reply::Text("The subagent is done."),
        ],
    );
    conversations.extend(conversation(
        "You are the subagent",
        vec![
            tool("folder", "Bash", json!({"command": "mkdir one"})),
            Reply::Text("The folder is there."),
        ],
    ));
    Session {
        name: "asking_a_subagent",
        request: "Ask a subagent",
        conversations,
        responses: vec![(Cue::Asked("folder"), Response::Answer(Answer::AllowOnce))],
        expected: vec![
            resumable(),
            Event::TurnStarted,
            started("agent", Work::Delegate("Make a folder".into())),
            Event::ApprovalRequested(Approval {
                asked_by: AskedBy::Subagent,
                ..approval("folder", run("mkdir one"), Grant::Run("mkdir one *".into()))
            }),
            ended("agent", StepResult::Done),
            ended("agent", StepResult::Done),
            Event::Writing("The subagent is done.".into()),
            Event::Replied("The subagent is done.".into()),
            finished(StartedBy::User),
        ],
        ..Session::default()
    }
}

fn conversation(opening: &'static str, replies: Vec<Reply>) -> Vec<Conversation> {
    vec![Conversation { opening, replies }]
}

fn tool(id: &'static str, name: &'static str, input: Value) -> Reply {
    Reply::Tool { id, name, input }
}

fn resumable() -> Event {
    Event::CanResume { from: NO_ID.into() }
}

fn finished(started_by: StartedBy) -> Event {
    Event::TurnEnded {
        started_by,
        outcome: Outcome::Finished,
    }
}

fn stopped() -> Event {
    Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Stopped,
    }
}

fn run(command: &str) -> Work {
    Work::Run(command.into())
}

fn started(id: &str, work: Work) -> Event {
    Event::StepStarted {
        id: id.into(),
        action: Action::Work(work),
    }
}

fn ended(id: &str, result: StepResult) -> Event {
    Event::StepEnded {
        id: id.into(),
        result,
    }
}

fn changed(kind: ChangeKind, added: usize, removed: usize) -> StepResult {
    StepResult::Changed(FileChange {
        file: "notes.md".into(),
        kind,
        added,
        removed,
    })
}

fn asked(step: &str, work: Work, for_session: Grant) -> Event {
    Event::ApprovalRequested(approval(step, work, for_session))
}

fn approval(step: &str, work: Work, for_session: Grant) -> Approval {
    Approval {
        id: NO_ID.into(),
        step: step.into(),
        asked_by: AskedBy::Agent,
        reason: None,
        action: Action::Work(work),
        change: None,
        settings: vec![],
        for_session: vec![for_session],
    }
}
