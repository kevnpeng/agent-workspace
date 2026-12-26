use crate::{
    comments, naming,
    project_files::{self, FileKind, Syntax},
};
use std::{fs, path::Path};

const LONGEST_SOURCE_FILE: usize = 400;

pub fn check(root: &Path) -> Result<(), String> {
    let mut broken = Vec::new();
    for path in project_files::list(root)? {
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
                let source = fs::read_to_string(root.join(&path))
                    .map_err(|error| format!("couldn't read {shown}: {error}"))?;
                broken.extend(
                    broken_rules(syntax, &source)
                        .into_iter()
                        .map(|(line, problem)| format!("{shown}:{line}: {problem}")),
                );
            }
        }
    }
    for problem in &broken {
        eprintln!("{problem}");
    }
    if broken.is_empty() {
        Ok(())
    } else {
        Err(format!("{} broken", broken.len()))
    }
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
