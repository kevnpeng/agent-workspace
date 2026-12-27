use super::*;
use serde_json::{Value, json};
use session_model::Approval;
use std::{fs, path::Path};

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
                        NEVER_SHOWN.contains(&name) || shows(approval, value),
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
            matches!(changed.events[..], [Event::TurnEnded { .. }]),
            "{} gives {:?}",
            changed.path,
            changed.events
        );
    }
}

fn changed_lines(kind: &str, unchanged: &[&str]) -> Vec<Changed> {
    let folder = ProjectFolder::new(PROJECT.into());
    let mut changed = Vec::new();
    for line in recorded_lines().iter().filter(|line| line["type"] == kind) {
        let earlier = receive(&line.to_string(), &folder);
        for path in fields_in(line) {
            if unchanged.contains(&path.as_str()) {
                continue;
            }
            for replacement in [
                None,
                Some(Value::Null),
                Some(json!(1234)),
                Some(json!("something else")),
                Some(json!(["something", "else"])),
                Some(json!({"something": "else"})),
            ] {
                let Some(line) = with_field(line, &path, replacement) else {
                    continue;
                };
                let Received { events, refused } = receive(&line.to_string(), &folder);
                changed.push(Changed {
                    line,
                    path: path.clone(),
                    events,
                    refused,
                    earlier_events: earlier.events.clone(),
                });
            }
        }
    }
    assert!(!changed.is_empty(), "no {kind} line was recorded");
    changed
}

fn recorded_lines() -> Vec<Value> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    fs::read_dir(folder)
        .expect("there are recordings")
        .flat_map(|file| {
            let path = file.expect("the folder is readable").path();
            let recording = fs::read_to_string(path).expect("the recording is readable");
            recording
                .lines()
                .map(|line| serde_json::from_str(line).expect("the line is valid JSON"))
                .collect::<Vec<_>>()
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

fn shows(approval: &Approval, value: &Value) -> bool {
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
