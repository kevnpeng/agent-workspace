use session_model::{Action, Change, Grant, Setting, Target, Work};

pub fn question(action: &Action) -> (&'static str, &str) {
    match action {
        Action::Look(Target::File(file)) => ("Read", file),
        Action::Look(Target::Pattern(pattern)) => ("Search for", pattern),
        Action::Work(Work::Edit(file)) => ("Edit", file),
        Action::Work(Work::Write(file)) => ("Write", file),
        Action::Work(Work::Run(command)) => ("Run", command),
        Action::Work(Work::Delegate(task)) => ("Start a subagent to", task),
        Action::Work(Work::Fetch(address)) => ("Fetch", address),
        Action::Work(Work::UseTool(tool)) => ("Use", tool),
    }
}

pub fn about_the_change(change: &Change) -> Option<&'static str> {
    match change {
        Change::Replace {
            everywhere: true, ..
        } => Some("Changes every match in the file"),
        Change::Write(content) if content.is_empty() => Some("Leaves the file empty"),
        Change::Replace { .. } | Change::Write(_) => None,
    }
}

pub fn changed_lines(change: &Change) -> String {
    let marked = |mark: char, text: &str| -> Vec<_> {
        text.lines().map(|line| format!("{mark}{line}")).collect()
    };
    match change {
        Change::Replace { old, new, .. } => [marked('-', old), marked('+', new)].concat(),
        Change::Write(content) => marked('+', content),
    }
    .join("\n")
}

pub fn listed(settings: &[Setting]) -> String {
    let lines: Vec<_> = settings
        .iter()
        .map(|Setting { name, value }| format!("{name}: {value}"))
        .collect();
    lines.join("\n")
}

pub fn session_scope(grants: &[Grant]) -> Option<String> {
    match grants {
        [] | [Grant::ThisCommand(_)] => None,
        _ => {
            let grants: Vec<_> = grants.iter().map(described).collect();
            Some(format!("For this session: {}", grants.join(", ")))
        }
    }
}

fn described(grant: &Grant) -> String {
    match grant {
        Grant::ThisCommand(_) => "this command".into(),
        Grant::Run(pattern) => format!("run {pattern}"),
        Grant::Read(pattern) => format!("read {pattern}"),
        Grant::Use {
            tool,
            pattern: Some(pattern),
        } => format!("use {tool} for {pattern}"),
        Grant::Use {
            tool,
            pattern: None,
        } => format!("any use of {tool}"),
        Grant::ChangeFiles => {
            "all file changes, including commands that move or delete files".into()
        }
        Grant::WorkIn(folder) => format!("treat {folder} as part of the project"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_shows_what_goes_and_what_comes() {
        let replace = |old: &str, new: &str, everywhere| Change::Replace {
            old: old.into(),
            new: new.into(),
            everywhere,
        };
        for (change, note, lines) in [
            (replace("a\nb", "c", false), None, "-a\n-b\n+c"),
            (
                replace("a", "", true),
                Some("Changes every match in the file"),
                "-a",
            ),
            (Change::Write("one\ntwo\n".into()), None, "+one\n+two"),
            (Change::Write("".into()), Some("Leaves the file empty"), ""),
        ] {
            assert_eq!(about_the_change(&change), note);
            assert_eq!(changed_lines(&change), lines);
        }
    }

    #[test]
    fn the_session_scope_shows_whenever_it_is_wider_than_the_question() {
        for (grants, shown) in [
            (vec![], None),
            (vec![Grant::ThisCommand("npm test".into())], None),
            (
                vec![Grant::Run("rm *".into())],
                Some("For this session: run rm *"),
            ),
            (
                vec![
                    Grant::ThisCommand("touch /b/c".into()),
                    Grant::WorkIn("/b".into()),
                ],
                Some("For this session: this command, treat /b as part of the project"),
            ),
            (
                vec![Grant::ChangeFiles],
                Some(
                    "For this session: all file changes, including commands that move or delete files",
                ),
            ),
        ] {
            assert_eq!(session_scope(&grants).as_deref(), shown);
        }
    }
}
