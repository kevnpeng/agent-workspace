use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
};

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
    let output = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .map_err(|error| format!("couldn't start git: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let names = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
    Ok(names
        .split_terminator('\0')
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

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
