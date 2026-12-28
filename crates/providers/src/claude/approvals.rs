use super::{
    messages::{Behavior, Mode, Permission, ReasonType, Rule, ToolRequest},
    tools::{self, Described, ProjectFolder},
};
use session_model::{Action, Approval, AskedBy, Grant, Setting, Work};
use std::sync::Arc;

pub fn approval(id: String, request: ToolRequest, folder: &ProjectFolder) -> Approval {
    let Described {
        action,
        change,
        mut settings,
    } = tools::describe(&request.tool_name, &request.input, folder);
    let skips_a_sandbox = settings
        .iter_mut()
        .find(|setting| **setting == Setting::SkipsAnySandbox);
    let reason = match (request.decision_reason_type, skips_a_sandbox) {
        (Some(ReasonType::Generic), _) => None,
        (Some(ReasonType::LeavesTheSandbox), Some(setting)) => {
            *setting = Setting::OutsideTheSandbox;
            None
        }
        (Some(ReasonType::LeavesTheSandbox | ReasonType::Specific) | None, _) => {
            request.decision_reason
        }
    };
    let for_session = if request.suppress_always_allow_rule {
        Vec::new()
    } else {
        narrowest_grants(request.permission_suggestions, &action, folder)
    };
    Approval {
        id: id.into(),
        step: request.tool_use_id.into(),
        asked_by: match request.agent_id {
            Some(_) => AskedBy::Subagent,
            None => AskedBy::Agent,
        },
        reason: reason.map(Arc::from),
        action,
        change,
        settings,
        for_session,
    }
}

fn narrowest_grants(
    suggestions: Vec<Permission>,
    action: &Action,
    project: &ProjectFolder,
) -> Vec<Grant> {
    let mut rules = Vec::new();
    let mut all_changes = Vec::new();
    let mut folders = Vec::new();
    for suggestion in suggestions {
        match suggestion {
            Permission::AddRules {
                rules: suggested,
                behavior: Behavior::Allow,
                ..
            } => rules.extend(suggested.into_iter().map(|rule| grant(rule, action))),
            Permission::SetMode {
                mode: Mode::AcceptEdits,
                ..
            } => all_changes.push(Grant::ChangeFiles),
            Permission::AddDirectories { directories, .. } => {
                let outside = directories.into_iter().filter(|it| !project.contains(it));
                folders.extend(outside.map(|it| Grant::WorkIn(it.into())));
            }
            Permission::AddRules { .. } | Permission::SetMode { .. } | Permission::Other => {}
        }
    }
    if rules.iter().any(|rule| allows_any_input(rule, action)) {
        return Vec::new();
    }
    let mut grants = if rules.is_empty() { all_changes } else { rules };
    grants.append(&mut folders);
    grants
}

fn grant(rule: Rule, action: &Action) -> Grant {
    let pattern = rule.rule_content.map(Arc::from);
    match (rule.tool_name.as_str(), pattern) {
        ("Bash", Some(pattern)) => match action {
            Action::Work(Work::Run(command)) if *command == pattern && is_exact(&pattern) => {
                Grant::ThisCommand(pattern)
            }
            Action::Work(_) | Action::Look(_) => Grant::Run(pattern),
        },
        ("Read", Some(pattern)) => Grant::Read(pattern),
        (tool, pattern) => Grant::Use {
            tool: tool.into(),
            pattern,
        },
    }
}

fn allows_any_input(rule: &Grant, action: &Action) -> bool {
    match (rule, action) {
        (Grant::Run(pattern), Action::Work(Work::Run(command))) => {
            is_exact(pattern) && command.replace("||", "").contains(['|', '<'])
        }
        _ => false,
    }
}

fn is_exact(pattern: &str) -> bool {
    !pattern.contains('*')
}

#[cfg(test)]
mod tests;
