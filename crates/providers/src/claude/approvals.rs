use super::{
    messages::{Behavior, Destination, Mode, Permission, Rule, ToolRequest},
    tools::{self, ProjectFolder},
};
use serde::Serialize;
use session_model::{Answer, Approval, Grant};
use std::sync::Arc;

const DENIED: &str = "The user denied this.";
const UNSUPPORTED: &str = "This app can't answer this kind of request.";

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Control<'a> {
    ControlResponse { response: Response<'a> },
    ControlRequest { request_id: &'a str, request: Order },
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

pub fn approval(id: String, request: ToolRequest, folder: &ProjectFolder) -> Approval {
    let for_session = if request.suppress_always_allow_rule {
        Vec::new()
    } else {
        narrowest_grants(request.permission_suggestions)
    };
    Approval {
        id: id.into(),
        step: request.tool_use_id.into(),
        action: tools::action(&request.tool_name, &request.input, folder),
        details: tools::details(&request.tool_name, &request.input),
        for_session,
    }
}

pub fn answer(approval: &str, answer: &Answer) -> String {
    let response = match answer {
        Answer::Deny => Verdict::Deny { message: DENIED },
        Answer::AllowOnce => Verdict::Allow {
            updated_permissions: Vec::new(),
        },
        Answer::AllowForSession(grants) => Verdict::Allow {
            updated_permissions: grants.iter().map(permission).collect(),
        },
    };
    line(&Control::ControlResponse {
        response: Response::Success {
            request_id: approval,
            response,
        },
    })
}

pub fn refusal(request: &str) -> String {
    line(&Control::ControlResponse {
        response: Response::Error {
            request_id: request,
            error: UNSUPPORTED,
        },
    })
}

pub fn stop_turn() -> String {
    line(&Control::ControlRequest {
        request_id: "stop-turn",
        request: Order::Interrupt,
    })
}

fn narrowest_grants(suggestions: Vec<Permission>) -> Vec<Grant> {
    let mut rules = Vec::new();
    let mut changes = Vec::new();
    for suggestion in suggestions {
        match suggestion {
            Permission::AddRules {
                rules: suggested,
                behavior: Behavior::Allow,
                ..
            } => rules.extend(suggested.into_iter().map(grant)),
            Permission::SetMode {
                mode: Mode::AcceptEdits,
                ..
            } => changes.push(Grant::ChangeFiles),
            Permission::AddDirectories { directories, .. } => {
                changes.extend(directories.into_iter().map(|it| Grant::WorkIn(it.into())));
            }
            Permission::AddRules { .. } | Permission::SetMode { .. } | Permission::Other => {}
        }
    }
    if rules.is_empty() { changes } else { rules }
}

fn grant(rule: Rule) -> Grant {
    let pattern = rule.rule_content.map(Arc::from);
    match (rule.tool_name.as_str(), pattern) {
        ("Bash", Some(pattern)) => Grant::Run(pattern),
        ("Read", Some(pattern)) => Grant::Read(pattern),
        (tool, pattern) => Grant::Use {
            tool: tool.into(),
            pattern,
        },
    }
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
mod tests;
