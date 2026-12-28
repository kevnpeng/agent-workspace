use session_model::{Action, Change, Grant, Setting, Target, Work};

pub struct Question<'a> {
    pub verb: &'static str,
    pub subject: &'a str,
    pub instead: &'static str,
    pub ending: &'static str,
}

pub fn question<'a>(action: &'a Action, settings: &[Setting]) -> Question<'a> {
    let (verb, subject, instead): (_, &str, _) = match action {
        Action::Look(Target::File(file)) => ("Read", file, "this file"),
        Action::Look(Target::Pattern(pattern)) => ("Search for", pattern, "this"),
        Action::Work(Work::Edit(file)) => ("Edit", file, "this file"),
        Action::Work(Work::Write(file)) => ("Write", file, "this file"),
        Action::Work(Work::Run(command)) => ("Run", command, "this command"),
        Action::Work(Work::Delegate(task)) => ("Start a subagent to", task, "do this"),
        Action::Work(Work::Fetch(address)) => ("Fetch", address, "this address"),
        Action::Work(Work::UseTool(tool)) => ("Use", tool, "this tool"),
    };
    Question {
        verb,
        subject,
        instead,
        ending: if settings.contains(&Setting::OutsideTheSandbox) {
            "\u{a0}outside the sandbox?"
        } else {
            "?"
        },
    }
}

pub fn consequences(settings: &[Setting]) -> Option<String> {
    let consequences: Vec<_> = settings
        .iter()
        .filter_map(|setting| match setting {
            Setting::OutsideTheSandbox => {
                Some("The sandbox won't limit which files or sites it can reach.")
            }
            Setting::SkipsAnySandbox => {
                Some("It asks to skip Claude Code's sandbox, if one is on.")
            }
            Setting::InTheBackground => Some("It keeps running in the background."),
            Setting::Other { .. } => None,
        })
        .collect();
    (!consequences.is_empty()).then(|| consequences.join(" "))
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
        .filter_map(|setting| match setting {
            Setting::Other { name, value } => Some(format!("{name}: {value}")),
            Setting::OutsideTheSandbox | Setting::SkipsAnySandbox | Setting::InTheBackground => {
                None
            }
        })
        .collect();
    lines.join("\n")
}

pub fn session_scope(grants: &[Grant]) -> Option<String> {
    let (commands, others): (Vec<_>, Vec<_>) = grants.iter().partition(|grant| match grant {
        Grant::ThisCommand(_) | Grant::Run(_) => true,
        Grant::Read(_) | Grant::Use { .. } | Grant::ChangeFiles | Grant::WorkIn(_) => false,
    });
    let covered: Vec<_> = others.into_iter().chain(commands).map(described).collect();
    (!covered.is_empty()).then(|| {
        format!(
            "\u{201c}Allow for this session\u{201d} covers {}.",
            covered.join(", and ")
        )
    })
}

pub fn others_waiting(amount: usize) -> Option<String> {
    match amount {
        0 => None,
        1 => Some("1 more request after this one".into()),
        _ => Some(format!("{amount} more requests after this one")),
    }
}

fn described(grant: &Grant) -> String {
    match grant {
        Grant::ThisCommand(_) => "this command, sandboxed or not".into(),
        Grant::Run(pattern) => match pattern.strip_suffix(" *") {
            Some(start) if !start.contains('*') => {
                format!("any command, sandboxed or not, starting with {start}")
            }
            Some(_) | None if pattern.contains('*') => {
                format!("any command, sandboxed or not, matching {pattern}")
            }
            Some(_) | None => format!("the command {pattern}, sandboxed or not"),
        },
        Grant::Read(pattern) => format!("reading {pattern}"),
        Grant::Use {
            tool,
            pattern: Some(pattern),
        } => format!("using {tool} for {pattern}"),
        Grant::Use {
            tool,
            pattern: None,
        } => format!("any use of {tool}"),
        Grant::ChangeFiles => {
            "all file changes, including commands that move or delete files".into()
        }
        Grant::WorkIn(folder) => format!("work in {folder} as if it were part of the project"),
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
    fn the_session_scope_names_everything_it_allows() {
        for (grants, shown) in [
            (vec![], None),
            (
                vec![Grant::ThisCommand("npm test".into())],
                Some("this command, sandboxed or not"),
            ),
            (
                vec![Grant::Run("make".into())],
                Some("the command make, sandboxed or not"),
            ),
            (
                vec![Grant::Run("rm *".into())],
                Some("any command, sandboxed or not, starting with rm"),
            ),
            (
                vec![Grant::Run("rm * /b *".into())],
                Some("any command, sandboxed or not, matching rm * /b *"),
            ),
            (
                vec![
                    Grant::ThisCommand("touch /b/c".into()),
                    Grant::WorkIn("/b".into()),
                ],
                Some(
                    "work in /b as if it were part of the project, and this command, sandboxed or not",
                ),
            ),
            (
                vec![Grant::ChangeFiles],
                Some("all file changes, including commands that move or delete files"),
            ),
        ] {
            let shown =
                shown.map(|it| format!("\u{201c}Allow for this session\u{201d} covers {it}."));
            assert_eq!(session_scope(&grants), shown);
        }
    }

    #[test]
    fn leaving_the_sandbox_is_part_of_the_question() {
        let run = Action::Work(Work::Run("deploy".into()));
        let other = Setting::Other {
            name: "color".into(),
            value: "true".into(),
        };
        for (settings, ending, says) in [
            (vec![], "?", None),
            (vec![other.clone()], "?", None),
            (
                vec![Setting::InTheBackground],
                "?",
                Some("It keeps running in the background."),
            ),
            (
                vec![Setting::SkipsAnySandbox],
                "?",
                Some("It asks to skip Claude Code's sandbox, if one is on."),
            ),
            (
                vec![other, Setting::OutsideTheSandbox],
                "\u{a0}outside the sandbox?",
                Some("The sandbox won't limit which files or sites it can reach."),
            ),
        ] {
            assert_eq!(question(&run, &settings).ending, ending);
            assert_eq!(consequences(&settings).as_deref(), says);
        }
    }
}
