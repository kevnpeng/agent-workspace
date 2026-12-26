use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use session_model::{Action, ChangeKind, FileChange, StepResult, Target, Work};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct ProjectFolder(PathBuf);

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

    fn short_name(&self, file: &str) -> Arc<str> {
        match Path::new(file).strip_prefix(&self.0) {
            Ok(inside) => inside.to_string_lossy().into(),
            Err(_) => file.into(),
        }
    }
}

pub fn action(tool: &str, input: &Value, folder: &ProjectFolder) -> Action {
    let text = |name| input.get(name).and_then(Value::as_str);
    let known = match tool {
        "Read" => text("file_path").map(|file| Action::Look(Target::File(folder.short_name(file)))),
        "Glob" | "Grep" => text("pattern").map(|text| Action::Look(Target::Pattern(text.into()))),
        "WebSearch" => text("query").map(|text| Action::Look(Target::Pattern(text.into()))),
        "Edit" => text("file_path").map(|file| Action::Work(Work::Edit(folder.short_name(file)))),
        "NotebookEdit" => {
            text("notebook_path").map(|file| Action::Work(Work::Edit(folder.short_name(file))))
        }
        "Write" => text("file_path").map(|file| Action::Work(Work::Write(folder.short_name(file)))),
        "Bash" => text("command").map(|command| Action::Work(Work::Run(command.into()))),
        "Agent" => text("description").map(|task| Action::Work(Work::Delegate(task.into()))),
        "WebFetch" => text("url").map(|address| Action::Work(Work::Fetch(address.into()))),
        _ => None,
    };
    known.unwrap_or_else(|| Action::Work(Work::UseTool(tool.into())))
}

pub fn details(tool: &str, input: &Value) -> Option<Arc<str>> {
    let change = match tool {
        "Edit" => field(input, |replaced: Replaced| replaced.to_text()),
        "Write" => field(input, |written: Written| marked('+', &written.content)),
        _ => None,
    };
    change
        .map(Arc::from)
        .or_else(|| everything_except(not_worth_repeating(tool), input))
}

fn not_worth_repeating(tool: &str) -> &'static [&'static str] {
    match tool {
        "Read" => &["file_path", "limit", "offset"],
        "NotebookEdit" => &["notebook_path"],
        "Glob" | "Grep" => &["pattern"],
        "WebSearch" => &["query"],
        "WebFetch" => &["url", "prompt"],
        "Bash" => &["command", "description", "timeout"],
        _ => &[],
    }
}

fn everything_except(names: &[&str], input: &Value) -> Option<Arc<str>> {
    let mut rest = input.clone();
    if let Some(fields) = rest.as_object_mut() {
        fields.retain(|name, _| !names.contains(&name.as_str()));
    }
    let rest = format!("{rest:#}");
    (rest != "{}").then(|| rest.into())
}

pub fn result(details: &Value, folder: &ProjectFolder) -> Option<StepResult> {
    let runs_in_the_background = field(details, |launched: Launched| {
        launched.is_async || launched.background_task_id.is_some()
    });
    if runs_in_the_background == Some(true) {
        return None;
    }
    let changed = field(details, |changed: Changed| changed.file_change(folder));
    Some(changed.map_or(StepResult::Done, StepResult::Changed))
}

fn field<T: DeserializeOwned, R>(value: &Value, read: impl FnOnce(T) -> R) -> Option<R> {
    T::deserialize(value).ok().map(read)
}

fn marked(mark: char, text: &str) -> String {
    let lines: Vec<_> = text.lines().map(|line| format!("{mark}{line}")).collect();
    lines.join("\n")
}

impl Replaced {
    fn to_text(&self) -> String {
        let scope = self.replace_all.then(|| "Everywhere in the file:".into());
        let changes = [marked('-', &self.old_string), marked('+', &self.new_string)];
        let changes = changes.into_iter().filter(|lines| !lines.is_empty());
        let text: Vec<_> = scope.into_iter().chain(changes).collect();
        text.join("\n")
    }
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
                Some(StepResult::Changed(FileChange {
                    file: file.into(),
                    kind,
                    added,
                    removed,
                }))
            );
        }
    }

    #[test]
    fn a_step_in_the_background_has_not_ended() {
        for (details, expected) in [
            (json!({"isAsync": true, "status": "async_launched"}), None),
            (json!({"stdout": "", "backgroundTaskId": "b1"}), None),
            (json!({"stdout": "ok"}), Some(StepResult::Done)),
            (json!("plain text"), Some(StepResult::Done)),
            (Value::Null, Some(StepResult::Done)),
        ] {
            assert_eq!(result(&details, &folder()), expected, "{details}");
        }
    }
}
