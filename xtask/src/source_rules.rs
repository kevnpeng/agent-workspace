use crate::{
    CHECKS, ci_steps, comments, naming,
    project_files::{self, FileKind, Syntax},
    provider_names, report, shared_lints, standard_library,
};
use std::{fs, path::Path};

const LONGEST_SOURCE_FILE: usize = 400;

pub fn check() -> Result<(), String> {
    let shared_limits = read(Path::new("clippy.toml"))?;
    let workflow = read(Path::new(ci_steps::WORKFLOW))?;
    let mut broken: Vec<_> = ci_steps::missing_checks(&workflow, CHECKS.map(|(name, _)| name))
        .into_iter()
        .map(|name| {
            format!(
                "{}: add a step that runs `cargo xtask check {name}`",
                ci_steps::WORKFLOW
            )
        })
        .collect();
    for path in project_files::list()? {
        let shown = path.display();
        if let Some(name) = naming::vague_path_name(&path) {
            broken.push(format!("{shown}: say what's in `{name}` in its name"));
        }
        match project_files::kind(&path) {
            FileKind::NotCode => {}
            FileKind::Unknown => broken.push(format!(
                "{shown}: add this kind of file to `project_files::kind`, so its comments are checked"
            )),
            FileKind::Code(syntax) => {
                let source = read(&path)?;
                if let Some(missing) = shared_lints::missing_text(&path, &source, &shared_limits) {
                    broken.push(format!(
                        "{shown}: add this, so the shared lints apply:\n{}",
                        missing.trim()
                    ));
                }
                if provider_names::applies_to(&path) {
                    broken.extend(
                        provider_names::lines_naming_a_provider(&source)
                            .into_iter()
                            .map(|(line, name)| {
                                format!("{shown}:{line}: only `providers` can know about `{name}`")
                            }),
                    );
                }
                if standard_library::is_banned_in(&path) {
                    broken.extend(
                        standard_library::ways_in(&path, &source)
                            .into_iter()
                            .map(|(line, problem)| format!("{shown}:{line}: {problem}")),
                    );
                }
                broken.extend(
                    broken_rules(syntax, &source)
                        .into_iter()
                        .map(|(line, problem)| format!("{shown}:{line}: {problem}")),
                );
            }
        }
    }
    report(&broken)
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("couldn't read {}: {error}", path.display()))
}

fn broken_rules(syntax: Syntax, source: &str) -> Vec<(usize, String)> {
    let mut broken: Vec<_> = comments::lines_with_comments(syntax, source)
        .into_iter()
        .map(|line| {
            (
                line,
                "remove this comment. Only a bare link is allowed".into(),
            )
        })
        .collect();
    if syntax == Syntax::Rust {
        broken.extend(
            naming::vague_modules(source)
                .into_iter()
                .map(|(line, name)| (line, format!("say what's in module `{name}` in its name"))),
        );
        let length = source.lines().count();
        if length > LONGEST_SOURCE_FILE {
            broken.push((
                length,
                format!("split this file. The limit is {LONGEST_SOURCE_FILE} lines"),
            ));
        }
    }
    broken
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_files_can_reach_the_limit_but_not_pass_it() {
        let longest = "a();\n".repeat(LONGEST_SOURCE_FILE);
        assert!(broken_rules(Syntax::Rust, &longest).is_empty());
        let too_long = format!("{longest}a();\n");
        assert_eq!(broken_rules(Syntax::Rust, &too_long).len(), 1);
    }
}
