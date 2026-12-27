use super::messages::{Behavior, Destination, Mode, Permission, Rule};
use serde::Serialize;
use session_model::{Answer, Approval, Grant};
use std::sync::Arc;

const DENIED: &str = "The user denied this.";
const UNSUPPORTED: &str = "This app can't answer this kind of request.";

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Outgoing<'a> {
    User {
        message: UserContent<'a>,
        priority: &'static str,
        uuid: &'a str,
    },
    ControlResponse {
        response: Response<'a>,
    },
    ControlRequest {
        request_id: &'static str,
        request: Order,
    },
}

#[derive(Serialize)]
struct UserContent<'a> {
    role: &'static str,
    content: &'a str,
}

#[derive(Serialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
enum Response<'a> {
    Success {
        request_id: &'a str,
        response: Verdict,
    },
    Error {
        request_id: &'a str,
        error: &'static str,
    },
}

#[derive(Serialize)]
#[serde(
    tag = "behavior",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
enum Verdict {
    Allow {
        #[serde(skip_serializing_if = "Vec::is_empty")]
        updated_permissions: Vec<Permission>,
    },
    Deny {
        message: &'static str,
    },
}

#[derive(Serialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
enum Order {
    Interrupt,
}

pub fn user_message(id: &str, request: &str) -> String {
    line(&Outgoing::User {
        message: UserContent {
            role: "user",
            content: request,
        },
        priority: "later",
        uuid: id,
    })
}

pub fn answer(approval: &Approval, answer: Answer) -> String {
    let response = match answer {
        Answer::Deny => Verdict::Deny { message: DENIED },
        Answer::AllowOnce => Verdict::Allow {
            updated_permissions: Vec::new(),
        },
        Answer::AllowForSession => Verdict::Allow {
            updated_permissions: approval.for_session.iter().map(permission).collect(),
        },
    };
    line(&Outgoing::ControlResponse {
        response: Response::Success {
            request_id: &approval.id,
            response,
        },
    })
}

pub fn refusal(request: &str) -> String {
    line(&Outgoing::ControlResponse {
        response: Response::Error {
            request_id: request,
            error: UNSUPPORTED,
        },
    })
}

pub fn stop_turn() -> String {
    line(&Outgoing::ControlRequest {
        request_id: "stop-turn",
        request: Order::Interrupt,
    })
}

fn permission(grant: &Grant) -> Permission {
    let rule = |tool: &str, pattern: Option<&Arc<str>>| Permission::AddRules {
        rules: vec![Rule {
            tool_name: tool.into(),
            rule_content: pattern.map(ToString::to_string),
        }],
        behavior: Behavior::Allow,
        destination: Destination::Session,
    };
    match grant {
        Grant::ThisCommand(command) => rule("Bash", Some(command)),
        Grant::Run(pattern) => rule("Bash", Some(pattern)),
        Grant::Read(pattern) => rule("Read", Some(pattern)),
        Grant::Use { tool, pattern } => rule(tool, pattern.as_ref()),
        Grant::ChangeFiles => Permission::SetMode {
            mode: Mode::AcceptEdits,
            destination: Destination::Session,
        },
        Grant::WorkIn(folder) => Permission::AddDirectories {
            directories: vec![folder.to_string()],
            destination: Destination::Session,
        },
    }
}

fn line(message: &impl Serialize) -> String {
    let mut line = serde_json::to_string(message).expect("the message is valid JSON");
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use session_model::{Action, AskedBy, Work};

    #[test]
    fn a_request_is_one_line_and_waits_for_its_own_turn() {
        assert_eq!(
            user_message("an-id", "say \"hi\"\nthen stop"),
            concat!(
                r#"{"type":"user","message":{"role":"user","content":"say \"hi\"\nthen stop"},"priority":"later","uuid":"an-id"}"#,
                "\n"
            )
        );
    }

    #[test]
    fn answers_match_what_claude_code_expects() {
        let approval = Approval {
            id: "approval".into(),
            step: "step".into(),
            asked_by: AskedBy::Agent,
            reason: None,
            action: Action::Work(Work::Run("mkdir two".into())),
            change: None,
            settings: vec![],
            for_session: vec![
                Grant::ThisCommand("mkdir two".into()),
                Grant::Run("mkdir two *".into()),
                Grant::Use {
                    tool: "mcp__tracker__list".into(),
                    pattern: None,
                },
                Grant::ChangeFiles,
                Grant::WorkIn("/other".into()),
            ],
        };
        for (answer, expected) in [
            (Answer::AllowOnce, json!({"behavior": "allow"})),
            (
                Answer::Deny,
                json!({"behavior": "deny", "message": "The user denied this."}),
            ),
            (
                Answer::AllowForSession,
                json!({"behavior": "allow", "updatedPermissions": [
                    {"type": "addRules", "behavior": "allow", "destination": "session",
                        "rules": [{"toolName": "Bash", "ruleContent": "mkdir two"}]},
                    {"type": "addRules", "behavior": "allow", "destination": "session",
                        "rules": [{"toolName": "Bash", "ruleContent": "mkdir two *"}]},
                    {"type": "addRules", "behavior": "allow", "destination": "session",
                        "rules": [{"toolName": "mcp__tracker__list"}]},
                    {"type": "setMode", "mode": "acceptEdits", "destination": "session"},
                    {"type": "addDirectories", "directories": ["/other"], "destination": "session"},
                ]}),
            ),
        ] {
            let line = super::answer(&approval, answer);
            assert!(line.ends_with('\n'));
            assert_eq!(
                parsed(&line),
                json!({"type": "control_response", "response":
                    {"subtype": "success", "request_id": "approval", "response": expected}})
            );
        }
    }

    #[test]
    fn stopping_and_refusing_match_what_claude_code_expects() {
        assert_eq!(
            parsed(&stop_turn()),
            json!({"type": "control_request", "request_id": "stop-turn", "request": {"subtype": "interrupt"}})
        );
        assert_eq!(
            parsed(&refusal("a")),
            json!({"type": "control_response", "response": {"subtype": "error", "request_id": "a",
                "error": "This app can't answer this kind of request."}})
        );
    }

    fn parsed(line: &str) -> Value {
        serde_json::from_str(line).expect("the line is valid JSON")
    }
}
