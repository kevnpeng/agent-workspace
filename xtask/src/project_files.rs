use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
};

const IN_A_COPY: &str = "If this is a copy of the project, run `git init` in it first.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    Rust,
    Toml,
    Yaml,
    Gitignore,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileKind {
    Code(Syntax),
    NotCode,
    Unknown,
}

pub fn kind(path: &Path) -> FileKind {
    match path.file_name().and_then(OsStr::to_str) {
        Some(".gitignore") => return FileKind::Code(Syntax::Gitignore),
        Some("Cargo.lock" | "LICENSE") => return FileKind::NotCode,
        Some(_) | None => {}
    }
    match path.extension().and_then(OsStr::to_str) {
        Some("rs") => FileKind::Code(Syntax::Rust),
        Some("toml") => FileKind::Code(Syntax::Toml),
        Some("yml" | "yaml") => FileKind::Code(Syntax::Yaml),
        Some("jsonl" | "md" | "otf" | "png") => FileKind::NotCode,
        Some(_) | None => FileKind::Unknown,
    }
}

pub fn list() -> Result<Vec<PathBuf>, String> {
    list_in(Path::new("."))
}

fn list_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let output = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(folder)
        .output()
        .map_err(|error| format!("couldn't start git: {error}"))?;
    if !output.status.success() {
        let problem = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{}\n{IN_A_COPY}", problem.trim()));
    }
    let names = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
    let files: Vec<_> = names
        .split_terminator('\0')
        .map(PathBuf::from)
        .filter(|path| folder.join(path).is_file())
        .collect();
    if files.is_empty() {
        return Err(format!("git lists no files here.\n{IN_A_COPY}"));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, process};

    #[test]
    fn a_copy_needs_its_own_repository() {
        let outer = env::temp_dir().join(format!("marimba-copy-{}", process::id()));
        let copy = outer.join("ignored");
        fs::create_dir_all(&copy).expect("the temporary folder is writable");
        fs::write(outer.join(".gitignore"), "ignored").expect("the folder is writable");
        fs::write(copy.join("Cargo.toml"), "").expect("the folder is writable");
        let start_repository = |folder| {
            let status = Command::new("git")
                .args(["init", "--quiet"])
                .current_dir(folder)
                .status();
            assert!(status.expect("git starts").success());
        };

        let outside_a_repository = list_in(&copy);
        start_repository(&outer);
        let ignored_by_a_repository = list_in(&copy);
        start_repository(&copy);
        let in_its_own_repository = list_in(&copy);
        fs::remove_dir_all(outer).expect("the folder is removed");

        for refused in [outside_a_repository, ignored_by_a_repository] {
            let problem = refused.expect_err("the files aren't known");
            assert!(problem.contains("git init"), "{problem}");
        }
        assert_eq!(in_its_own_repository, Ok(vec!["Cargo.toml".into()]));
    }

    #[test]
    fn kinds_come_from_the_file_name() {
        for (path, expected) in [
            ("xtask/src/main.rs", FileKind::Code(Syntax::Rust)),
            ("Cargo.toml", FileKind::Code(Syntax::Toml)),
            (".github/workflows/ci.yml", FileKind::Code(Syntax::Yaml)),
            (".gitignore", FileKind::Code(Syntax::Gitignore)),
            ("Cargo.lock", FileKind::NotCode),
            ("AGENTS.md", FileKind::NotCode),
            ("Body-Regular.otf", FileKind::NotCode),
            ("recordings/a.jsonl", FileKind::NotCode),
            ("run.sh", FileKind::Unknown),
            ("Makefile", FileKind::Unknown),
        ] {
            assert_eq!(kind(Path::new(path)), expected, "{path}");
        }
    }
}
