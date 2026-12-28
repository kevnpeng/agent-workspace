use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use session_model::{Action, Change, ChangeKind, FileChange, Setting, StepResult, Target, Work};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

type Inputs = &'static [&'static str];

pub struct ProjectFolder(PathBuf);

pub struct Described {
    pub action: Action,
    pub change: Option<Change>,
    pub settings: Vec<Setting>,
}

#[derive(Deserialize)]
struct Replaced {
    old_string: String,
    new_string: String,
    #[serde(default)]
    replace_all: bool,
}

#[derive(Deserialize)]
struct Written {
    content: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Launched {
    #[serde(default)]
    is_async: bool,
    background_task_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Changed {
    file_path: String,
    structured_patch: Vec<Hunk>,
    r#type: Option<String>,
    content: Option<String>,
}

#[derive(Deserialize)]
struct Hunk {
    lines: Vec<String>,
}

impl ProjectFolder {
    pub fn new(path: PathBuf) -> Self {
        Self(path)
    }

    pub fn contains(&self, path: &str) -> bool {
        Path::new(path).starts_with(&self.0)
    }

    fn short_name(&self, file: &str) -> Arc<str> {
        match Path::new(file).strip_prefix(&self.0) {
            Ok(inside) => inside.to_string_lossy().into(),
            Err(_) => file.into(),
        }
    }
}

pub fn action(tool: &str, input: &Value, folder: &ProjectFolder) -> Action {
    let (action, _) = question(tool, input, folder);
    action
}

pub fn describe(tool: &str, input: &Value, folder: &ProjectFolder) -> Described {
    let (action, in_the_question) = question(tool, input, folder);
    let (change, in_the_change) = change(tool, input).unzip();
    let shown = [in_the_question, in_the_change.unwrap_or_default()].concat();
    Described {
        action,
        change,
        settings: settings_except(&shown, tool, input),
    }
}

fn question(tool: &str, input: &Value, folder: &ProjectFolder) -> (Action, Inputs) {
    let text = |name| input.get(name).and_then(Value::as_str);
    let look_at = |file: &str| Action::Look(Target::File(folder.short_name(file)));
    let look_for = |pattern: &str| Action::Look(Target::Pattern(pattern.into()));
    let edit = |file: &str| Action::Work(Work::Edit(folder.short_name(file)));
    let write = |file: &str| Action::Work(Work::Write(folder.short_name(file)));
    let run = |command: &str| Action::Work(Work::Run(command.into()));
    let delegate = |task: &str| Action::Work(Work::Delegate(task.into()));
    let fetch = |address: &str| Action::Work(Work::Fetch(address.into()));
    let (action, inputs): (_, Inputs) = match tool {
        "Read" => (
            text("file_path").map(look_at),
            &["file_path", "limit", "offset"],
        ),
        "Glob" | "Grep" => (text("pattern").map(look_for), &["pattern"]),
        "WebSearch" => (text("query").map(look_for), &["query"]),
        "Edit" => (text("file_path").map(edit), &["file_path"]),
        "NotebookEdit" => (text("notebook_path").map(edit), &["notebook_path"]),
        "Write" => (text("file_path").map(write), &["file_path"]),
        "Bash" => (
            text("command").map(run),
            &["command", "description", "timeout"],
        ),
        "Agent" => (text("description").map(delegate), &["description"]),
        "WebFetch" => (text("url").map(fetch), &["url", "prompt"]),
        _ => (None, &[]),
    };
    match action {
        Some(action) => (action, inputs),
        None => (Action::Work(Work::UseTool(tool.into())), &[]),
    }
}

fn change(tool: &str, input: &Value) -> Option<(Change, Inputs)> {
    match tool {
        "Edit" => field(input, |replaced: Replaced| {
            let change = Change::Replace {
                old: replaced.old_string.into(),
                new: replaced.new_string.into(),
                everywhere: replaced.replace_all,
            };
            let inputs: Inputs = &["old_string", "new_string", "replace_all"];
            (change, inputs)
        }),
        "Write" => field(input, |written: Written| {
            let inputs: Inputs = &["content"];
            (Change::Write(written.content.into()), inputs)
        }),
        _ => None,
    }
}

fn settings_except(shown: &[&str], tool: &str, input: &Value) -> Vec<Setting> {
    let setting = |name: &str, value: &Value| match (tool, name, value) {
        ("Bash", "dangerouslyDisableSandbox", Value::Bool(true)) => Setting::OutsideTheSandbox,
        ("Bash" | "Agent", "run_in_background", Value::Bool(true)) => Setting::InTheBackground,
        _ => Setting::Other {
            name: name.into(),
            value: value
                .as_str()
                .map_or_else(|| value.to_string().into(), Arc::from),
        },
    };
    match input {
        Value::Object(inputs) => inputs
            .iter()
            .filter(|(name, _)| !shown.contains(&name.as_str()))
            .map(|(name, value)| setting(name, value))
            .collect(),
        Value::Null => Vec::new(),
        Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            vec![setting("input", input)]
        }
    }
}

pub fn moved_to_background(details: &Value) -> bool {
    let is_launch = |launched: Launched| launched.is_async || launched.background_task_id.is_some();
    field(details, is_launch).unwrap_or(false)
}

pub fn result(details: &Value, folder: &ProjectFolder) -> StepResult {
    let changed = field(details, |changed: Changed| changed.file_change(folder));
    changed.map_or(StepResult::Done, StepResult::Changed)
}

fn field<T: DeserializeOwned, R>(value: &Value, read: impl FnOnce(T) -> R) -> Option<R> {
    T::deserialize(value).ok().map(read)
}

impl Changed {
    fn file_change(&self, folder: &ProjectFolder) -> FileChange {
        let file = folder.short_name(&self.file_path);
        if self.r#type.as_deref() == Some("create") {
            FileChange {
                file,
                kind: ChangeKind::Created,
                added: self
                    .content
                    .as_deref()
                    .map_or(0, |content| content.lines().count()),
                removed: 0,
            }
        } else {
            FileChange {
                file,
                kind: ChangeKind::Edited,
                added: self.lines_marked('+'),
                removed: self.lines_marked('-'),
            }
        }
    }

    fn lines_marked(&self, mark: char) -> usize {
        self.structured_patch
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .filter(|line| line.starts_with(mark))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn folder() -> ProjectFolder {
        ProjectFolder::new("/work/ferry".into())
    }

    #[test]
    fn each_tool_says_what_it_works_on() {
        for (tool, input, expected) in [
            (
                "Read",
                json!({"file_path": "/work/ferry/src/a.ts"}),
                Action::Look(Target::File("src/a.ts".into())),
            ),
            (
                "Read",
                json!({"file_path": "/work/ferry-old/a.ts"}),
                Action::Look(Target::File("/work/ferry-old/a.ts".into())),
            ),
            (
                "Grep",
                json!({"pattern": "retry", "path": "/work/ferry"}),
                Action::Look(Target::Pattern("retry".into())),
            ),
            (
                "WebSearch",
                json!({"query": "backoff"}),
                Action::Look(Target::Pattern("backoff".into())),
            ),
            (
                "Edit",
                json!({"file_path": "/work/ferry/a.ts", "old_string": "a", "new_string": "b"}),
                Action::Work(Work::Edit("a.ts".into())),
            ),
            (
                "NotebookEdit",
                json!({"notebook_path": "/work/ferry/a.ipynb", "new_source": ""}),
                Action::Work(Work::Edit("a.ipynb".into())),
            ),
            (
                "Write",
                json!({"file_path": "/work/ferry/a.ts", "content": ""}),
                Action::Work(Work::Write("a.ts".into())),
            ),
            (
                "Bash",
                json!({"command": "ls", "description": "List files"}),
                Action::Work(Work::Run("ls".into())),
            ),
            (
                "Agent",
                json!({"description": "Find callers", "prompt": "…"}),
                Action::Work(Work::Delegate("Find callers".into())),
            ),
            (
                "WebFetch",
                json!({"url": "https://example.com", "prompt": "…"}),
                Action::Work(Work::Fetch("https://example.com".into())),
            ),
            (
                "mcp__tracker__list",
                json!({"file_path": "a.ts"}),
                Action::Work(Work::UseTool("mcp__tracker__list".into())),
            ),
            (
                "Read",
                json!({"somewhere": "else"}),
                Action::Work(Work::UseTool("Read".into())),
            ),
        ] {
            assert_eq!(action(tool, &input, &folder()), expected, "{tool} {input}");
        }
    }

    #[test]
    fn a_result_counts_changed_lines() {
        let edited = json!({"filePath": "/work/ferry/a.ts", "structuredPatch": [
            {"oldStart": 1, "lines": [" same", "-old", "+new", "+newer"]},
            {"oldStart": 9, "lines": ["-gone"]},
        ]});
        let created = json!({"type": "create", "filePath": "/work/ferry/b.ts", "content": "one\ntwo\n", "structuredPatch": []});
        let overwritten = json!({"type": "update", "filePath": "/work/ferry/b.ts", "content": "one\n", "structuredPatch": [{"lines": ["-two"]}]});
        for (details, file, kind, added, removed) in [
            (edited, "a.ts", ChangeKind::Edited, 2, 2),
            (created, "b.ts", ChangeKind::Created, 2, 0),
            (overwritten, "b.ts", ChangeKind::Edited, 0, 1),
        ] {
            assert_eq!(
                result(&details, &folder()),
                StepResult::Changed(FileChange {
                    file: file.into(),
                    kind,
                    added,
                    removed,
                })
            );
        }
    }

    #[test]
    fn only_a_launch_moves_to_the_background() {
        for (details, expected) in [
            (json!({"isAsync": true, "status": "async_launched"}), true),
            (json!({"stdout": "", "backgroundTaskId": "b1"}), true),
            (json!({"stdout": "ok"}), false),
            (json!("plain text"), false),
            (Value::Null, false),
        ] {
            assert_eq!(moved_to_background(&details), expected, "{details}");
        }
    }
}
