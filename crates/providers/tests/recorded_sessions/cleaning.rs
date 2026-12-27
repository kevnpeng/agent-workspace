use crate::scripted_api::ROOT;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

pub const NO_ID: &str = "00000000-0000-0000-0000-000000000000";

const NAMES_THAT_VARY: [&str; 7] = [
    "agent_id",
    "agentId",
    "backgroundTaskId",
    "messaging_socket_path",
    "run_id",
    "runId",
    "task_id",
];
const TIME_NAMES: [&str; 2] = ["timestamp", "written_at"];
const TIME_IN_TEXT: &str = "duration_ms: ";
const DASHES_IN_AN_ID: [usize; 4] = [8, 13, 18, 23];

pub fn clean(output: &str, root: &Path) -> String {
    let root = root.display().to_string();
    let output = output
        .replace(&root, ROOT)
        .replace(&folder_name(&root), &folder_name(ROOT));
    let mut lines: Vec<Value> = output
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    if let Some(end) = lines.iter().rposition(|line| line["type"] == "result") {
        lines.truncate(end + 1);
    }
    let mut ids = Vec::new();
    lines.iter().for_each(|line| find_ids(line, &mut ids));
    lines
        .into_iter()
        .map(|line| format!("{}\n", without_noise(line, &ids)))
        .collect()
}

fn folder_name(path: &str) -> String {
    path.replace(|letter: char| !letter.is_ascii_alphanumeric(), "-")
}

fn find_ids(value: &Value, ids: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                match value.as_str() {
                    Some(id) if !id.is_empty() && NAMES_THAT_VARY.contains(&name.as_str()) => {
                        ids.push(id.into())
                    }
                    Some(_) | None => find_ids(value, ids),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| find_ids(item, ids)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn without_noise(value: Value, ids: &[String]) -> Value {
    match value {
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, value)| {
                let value = if value.is_string() && TIME_NAMES.contains(&name.as_str()) {
                    "".into()
                } else {
                    without_noise(value, ids)
                };
                (name, value)
            })
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .collect(),
        Value::Array(items) => items
            .into_iter()
            .map(|item| without_noise(item, ids))
            .collect(),
        Value::String(text) => {
            let text = ids.iter().fold(text, |text, id| text.replace(id, NO_ID));
            without_uuids(&without_times(&text)).into()
        }
        Value::Number(_) => 0.into(),
        Value::Null | Value::Bool(_) => value,
    }
}

fn without_times(text: &str) -> String {
    let mut parts = text.split(TIME_IN_TEXT);
    let start = parts.next().unwrap_or_default().to_owned();
    parts.fold(start, |text, part| {
        let after = part.trim_start_matches(|digit: char| digit.is_ascii_digit());
        format!("{text}{TIME_IN_TEXT}0{after}")
    })
}

fn without_uuids(text: &str) -> String {
    let mut cleaned = String::new();
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let length = match rest.get(..NO_ID.len()) {
            Some(start) if is_uuid(start) => {
                cleaned.push_str(NO_ID);
                NO_ID.len()
            }
            Some(_) | None => {
                cleaned.push(letter);
                letter.len_utf8()
            }
        };
        rest = &rest[length..];
    }
    cleaned
}

fn is_uuid(text: &str) -> bool {
    text.char_indices().all(|(index, letter)| {
        if DASHES_IN_AN_ID.contains(&index) {
            letter == '-'
        } else {
            letter.is_ascii_hexdigit()
        }
    })
}

#[test]
fn only_noise_is_removed() {
    let uuid = "354b770a-0840-45d2-a625-bde35e65a3d3";
    let output = format!(
        r#"{{"type":"user","task_id":"b1x","cwd":"/tmp/a_1/project","notes":"-tmp-a-1-project","text":"é {uuid}, b1x, duration_ms: 23</usage>","is_error":false,"timestamp":"2026","run_id":"","ttft_ms":7,"result":null}}
{{"type":"result"}}
{{"type":"command_lifecycle"}}
"#
    );
    let expected = format!(
        r#"{{"cwd":"/recording/project","is_error":false,"notes":"-recording-project","result":null,"run_id":"","task_id":"{NO_ID}","text":"é {NO_ID}, {NO_ID}, duration_ms: 0</usage>","timestamp":"","ttft_ms":0,"type":"user"}}
{{"type":"result"}}
"#
    );
    assert_eq!(clean(&output, Path::new("/tmp/a_1")), expected);
}
