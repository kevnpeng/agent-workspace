use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use session_model::{Action, ChangeKind, FileChange, StepResult, Target, Work};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct ProjectFolder(PathBuf);

#[derive(Deserialize)]
struct Named {
    #[serde(alias = "notebook_path")]
    file_path: String,
}

#[derive(Deserialize)]
struct Searched {
    #[serde(alias = "query")]
    pattern: String,
}

#[derive(Deserialize)]
struct Ran {
    command: String,
}

#[derive(Deserialize)]
struct Delegated {
    description: String,
}

#[derive(Deserialize)]
struct Fetched {
    url: String,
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
    let known = match tool {
        "Read" => field(input, |read: Named| {
            Action::Look(Target::File(folder.short_name(&read.file_path)))
        }),
        "Glob" | "Grep" | "WebSearch" => field(input, |search: Searched| {
            Action::Look(Target::Pattern(search.pattern.into()))
        }),
        "Edit" | "NotebookEdit" => field(input, |edit: Named| {
            Action::Work(Work::Edit(folder.short_name(&edit.file_path)))
        }),
        "Write" => field(input, |write: Named| {
            Action::Work(Work::Write(folder.short_name(&write.file_path)))
        }),
        "Bash" => field(input, |run: Ran| {
            Action::Work(Work::Run(run.command.into()))
        }),
        "Agent" | "Task" => field(input, |agent: Delegated| {
            Action::Work(Work::Delegate(agent.description.into()))
        }),
        "WebFetch" => field(input, |fetch: Fetched| {
            Action::Work(Work::Fetch(fetch.url.into()))
        }),
        _ => None,
    };
    known.unwrap_or_else(|| Action::Work(Work::UseTool(tool.into())))
}

pub fn result(is_error: bool, details: &Value, folder: &ProjectFolder) -> Option<StepResult> {
    if is_error {
        return Some(StepResult::Failed);
    }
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
                result(false, &details, &folder()),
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
        for (is_error, details, expected) in [
            (
                false,
                json!({"isAsync": true, "status": "async_launched"}),
                None,
            ),
            (false, json!({"stdout": "", "backgroundTaskId": "b1"}), None),
            (false, json!({"stdout": "ok"}), Some(StepResult::Done)),
            (false, json!("plain text"), Some(StepResult::Done)),
            (false, Value::Null, Some(StepResult::Done)),
            (true, json!("Error: Exit code 1"), Some(StepResult::Failed)),
        ] {
            assert_eq!(result(is_error, &details, &folder()), expected, "{details}");
        }
    }
}
