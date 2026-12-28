use super::*;
use serde_json::{Value, json};
use session_model::{
    Answer, Approval, AskedBy, Entry, LookState, Problem, Session, Setting, StepState,
};
use std::{fs, mem, path::Path, sync::Arc};

const PROJECT: &str = "/recording/project";
const NEVER_SHOWN: [&str; 4] = ["description", "limit", "offset", "timeout"];

struct Changed {
    line: Value,
    path: String,
    events: Vec<Event>,
    refused: Option<String>,
    earlier_events: Vec<Event>,
}

#[test]
fn an_approval_shows_what_it_would_allow_or_is_refused() {
    for changed in changed_lines("control_request", &["/type", "/request/subtype"]) {
        match &changed.events[..] {
            [Event::ApprovalRequested(approval)] => {
                for (name, value) in inputs(&changed.line["request"]["input"]) {
                    assert!(
                        NEVER_SHOWN.contains(&name) || shows(approval, name, value),
                        "{} hides {name}: {approval:?}",
                        changed.path
                    );
                }
            }
            [Event::Failed(_)] => {
                let can_be_refused = changed.line["request_id"].is_string();
                assert_eq!(
                    changed.refused.is_some(),
                    can_be_refused,
                    "{}",
                    changed.path
                );
            }
            events => panic!("{} gives {events:?}", changed.path),
        }
    }
}

#[test]
fn a_reply_or_a_step_never_disappears() {
    let skipped_on_purpose = [
        "/type",
        "/error",
        "/parent_tool_use_id",
        "/message/content/0/type",
    ];
    for changed in changed_lines("assistant", &skipped_on_purpose) {
        assert!(
            changed.earlier_events.is_empty() || !changed.events.is_empty(),
            "{} hides {:?}",
            changed.path,
            changed.earlier_events
        );
    }
}

#[test]
fn a_result_always_ends_the_turn() {
    for changed in changed_lines("result", &["/type"]) {
        assert!(
            matches!(
                changed.events[..],
                [Event::TurnEnded { .. } | Event::ConversationLost { .. }]
            ),
            "{} gives {:?}",
            changed.path,
            changed.events
        );
    }
}

#[test]
fn a_step_ends_with_its_turn_and_shows_any_result_it_gave() {
    let folder = ProjectFolder::new(PROJECT.into());
    let read = |line: &Value| receive(&line.to_string(), &folder).events;
    for recording in recordings() {
        let mut events: Vec<_> = recording.iter().map(read).collect();
        for (index, line) in recording.iter().enumerate() {
            let unchanged: &[&str] = match line["type"].as_str() {
                Some("user" | "control_cancel_request") => &[],
                Some("system") => &["/type", "/subtype", "/tool_use_id"],
                _ => continue,
            };
            for (path, changed) in changes(line, unchanged) {
                let original = mem::replace(&mut events[index], read(&changed));
                let session = session_after(&events);
                assert!(
                    session.approvals().is_empty() && !session.entries().iter().any(is_unfinished),
                    "{path} of {line} leaves {:#?} and {:#?}",
                    session.approvals(),
                    session.entries()
                );
                assert_eq!(
                    session.entries().iter().map(unknown_results).sum::<usize>(),
                    steps_without_a_known_result(&events),
                    "{path} of {line} gives {:#?}",
                    session.entries()
                );
                events[index] = original;
            }
        }
    }
}

fn session_after(events: &[Vec<Event>]) -> Session {
    let mut session = Session::start("one".into());
    for event in events.iter().flatten() {
        session.apply(event.clone());
        if let Event::ApprovalRequested(approval) = event
            && approval.asked_by == AskedBy::Subagent
        {
            session.answer(&approval.id, Answer::AllowOnce);
        }
    }
    session
}

fn steps_without_a_known_result(events: &[Vec<Event>]) -> usize {
    let has_a_known_result = |step: &Arc<str>| {
        events.iter().flatten().any(|event| {
            matches!(event, Event::StepEnded { id, result }
                if id == step && *result != StepResult::Unknown)
        })
    };
    events
        .iter()
        .flatten()
        .filter(|event| matches!(event, Event::StepStarted { id, .. } if !has_a_known_result(id)))
        .count()
}

fn unknown_results(entry: &Entry) -> usize {
    match entry {
        Entry::Step(step) => usize::from(step.state == StepState::Ended(StepResult::Unknown)),
        Entry::Look(look) => match look.state() {
            LookState::Unfinished {
                targets,
                problem: Problem::Unknown,
            } => targets,
            LookState::Unfinished { .. }
            | LookState::Running
            | LookState::Waiting
            | LookState::Done => 0,
        },
        Entry::Request { .. }
        | Entry::Writing(_)
        | Entry::Reply(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => 0,
    }
}

fn is_unfinished(entry: &Entry) -> bool {
    match entry {
        Entry::Step(step) => matches!(step.state, StepState::Running | StepState::Waiting),
        Entry::Look(look) => matches!(look.state(), LookState::Running | LookState::Waiting),
        Entry::Request { .. }
        | Entry::Writing(_)
        | Entry::Reply(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => false,
    }
}

fn changed_lines(kind: &str, unchanged: &[&str]) -> Vec<Changed> {
    let folder = ProjectFolder::new(PROJECT.into());
    let mut changed = Vec::new();
    let recorded = recordings().concat();
    for original in recorded.iter().filter(|line| line["type"] == kind) {
        let earlier = receive(&original.to_string(), &folder);
        for (path, line) in changes(original, unchanged) {
            let Received { events, refused } = receive(&line.to_string(), &folder);
            changed.push(Changed {
                line,
                path,
                events,
                refused,
                earlier_events: earlier.events.clone(),
            });
        }
    }
    assert!(!changed.is_empty(), "no {kind} line was recorded");
    changed
}

fn changes(line: &Value, unchanged: &[&str]) -> Vec<(String, Value)> {
    let replacements = [
        None,
        Some(Value::Null),
        Some(json!(1234)),
        Some(json!("something else")),
        Some(json!(["something", "else"])),
        Some(json!({"something": "else"})),
    ];
    fields_in(line)
        .into_iter()
        .filter(|path| !unchanged.contains(&path.as_str()))
        .flat_map(|path| {
            replacements.iter().filter_map(move |replacement| {
                let changed = with_field(line, &path, replacement.clone())?;
                Some((path.clone(), changed))
            })
        })
        .collect()
}

fn recordings() -> Vec<Vec<Value>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    fs::read_dir(folder)
        .expect("there are recordings")
        .map(|file| {
            let path = file.expect("the folder is readable").path();
            let recording = fs::read_to_string(path).expect("the recording is readable");
            recording
                .lines()
                .map(|line| serde_json::from_str(line).expect("the line is valid JSON"))
                .collect()
        })
        .collect()
}

fn fields_in(value: &Value) -> Vec<String> {
    let inner: Vec<(String, &Value)> = match value {
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| {
                let name = name.replace('~', "~0").replace('/', "~1");
                (format!("/{name}"), value)
            })
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (format!("/{index}"), item))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    };
    inner
        .into_iter()
        .flat_map(|(name, value)| {
            let within = fields_in(value).into_iter();
            let paths: Vec<_> = within.map(|path| format!("{name}{path}")).collect();
            [vec![name], paths].concat()
        })
        .collect()
}

fn with_field(line: &Value, path: &str, replacement: Option<Value>) -> Option<Value> {
    let mut line = line.clone();
    if let Some(replacement) = replacement {
        *line.pointer_mut(path)? = replacement;
    } else {
        let (parent, name) = path.rsplit_once('/')?;
        let name = name.replace("~1", "/").replace("~0", "~");
        line.pointer_mut(parent)?.as_object_mut()?.remove(&name);
    }
    Some(line)
}

fn inputs(input: &Value) -> Vec<(&str, &Value)> {
    match input {
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| (name.as_str(), value))
            .collect(),
        Value::Null => Vec::new(),
        Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            vec![("input", input)]
        }
    }
}

fn shows(approval: &Approval, name: &str, value: &Value) -> bool {
    let named: &[Setting] = match name {
        "dangerouslyDisableSandbox" => &[Setting::OutsideTheSandbox, Setting::SkipsAnySandbox],
        "run_in_background" => &[Setting::InTheBackground],
        _ => &[],
    };
    if named
        .iter()
        .any(|setting| approval.settings.contains(setting))
    {
        return *value == Value::Bool(true);
    }
    let shown = format!(
        "{:?}",
        (&approval.action, &approval.change, &approval.settings)
    );
    let text = value
        .as_str()
        .map_or_else(|| value.to_string(), Into::into)
        .replace(&format!("{PROJECT}/"), "");
    shown.contains(&text) || shown.contains(&format!("{text:?}"))
}
