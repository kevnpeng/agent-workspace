use super::messages::Mode;
use serde::Serialize;
use session_model::Grant;

const ALWAYS: [&str; 11] = [
    "--print",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--include-partial-messages",
    "--permission-prompt-tool",
    "stdio",
    "--disallowed-tools",
    "AskUserQuestion,CronCreate,ScheduleWakeup",
];

#[derive(Serialize)]
struct Settings {
    permissions: Permissions,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Permissions {
    allow: Vec<String>,
    additional_directories: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_mode: Option<Mode>,
}

pub fn arguments(resume_from: Option<&str>, allowed: &[Grant]) -> Vec<String> {
    let mut arguments: Vec<String> = ALWAYS.map(Into::into).into();
    if let Some(session) = resume_from {
        arguments.extend(["--resume".into(), session.into()]);
    }
    if !allowed.is_empty() {
        arguments.extend(["--settings".into(), settings(allowed)]);
    }
    arguments
}

fn settings(allowed: &[Grant]) -> String {
    let mut permissions = Permissions::default();
    for grant in allowed {
        match grant {
            Grant::ThisCommand(command) | Grant::Run(command) => {
                permissions.allow.push(rule("Bash", Some(command)));
            }
            Grant::Read(pattern) => permissions.allow.push(rule("Read", Some(pattern))),
            Grant::Use { tool, pattern } => {
                permissions.allow.push(rule(tool, pattern.as_deref()));
            }
            Grant::ChangeFiles => permissions.default_mode = Some(Mode::AcceptEdits),
            Grant::WorkIn(folder) => permissions.additional_directories.push(folder.to_string()),
        }
    }
    serde_json::to_string(&Settings { permissions }).expect("the settings are valid JSON")
}

fn rule(tool: &str, content: Option<&str>) -> String {
    let Some(content) = content else {
        return tool.into();
    };
    let content = content
        .replace('\\', r"\\")
        .replace('(', r"\(")
        .replace(')', r"\)");
    format!("{tool}({content})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_session_with_nothing_allowed_adds_nothing() {
        assert_eq!(arguments(None, &[]), ALWAYS);
    }

    #[test]
    fn a_resumed_session_keeps_exactly_what_was_allowed() {
        let allowed = [
            Grant::ThisCommand(r#"touch "d) Bash(e\f.txt""#.into()),
            Grant::Run("mkdir two *".into()),
            Grant::Read("//tmp/**".into()),
            Grant::Use {
                tool: "WebFetch".into(),
                pattern: Some("domain:example.com".into()),
            },
            Grant::Use {
                tool: "mcp__tracker__list".into(),
                pattern: None,
            },
            Grant::ChangeFiles,
            Grant::WorkIn("/other".into()),
        ];
        let arguments = arguments(Some("claude-1"), &allowed);
        assert_eq!(
            arguments[ALWAYS.len()..][..3],
            ["--resume", "claude-1", "--settings"]
        );
        let settings: serde_json::Value =
            serde_json::from_str(arguments.last().expect("there are settings"))
                .expect("the settings are JSON");
        assert_eq!(
            settings,
            serde_json::json!({"permissions": {
                "allow": [
                    r#"Bash(touch "d\) Bash\(e\\f.txt")"#,
                    "Bash(mkdir two *)",
                    "Read(//tmp/**)",
                    "WebFetch(domain:example.com)",
                    "mcp__tracker__list",
                ],
                "additionalDirectories": ["/other"],
                "defaultMode": "acceptEdits",
            }})
        );
    }
}
