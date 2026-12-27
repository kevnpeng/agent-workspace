use crate::{cargo, cargo_command, git};
use std::fs;

const VERSION: &str = "27.1.0";
const DIFF: &str = "target/mutants.diff";

pub fn run() -> Result<(), String> {
    require_cargo_mutants()?;
    let untracked = git(&["ls-files", "--others", "--exclude-standard", "--", "*.rs"])?;
    if !untracked.is_empty() {
        return Err(format!("`git add` these files first:\n{untracked}"));
    }
    let diff = git(&[
        "diff-index",
        "--merge-base",
        "--find-renames",
        "--patch",
        "origin/main",
        "--",
        "*.rs",
    ])?;
    fs::write(DIFF, diff).map_err(|error| format!("couldn't write {DIFF}: {error}"))?;
    cargo(&["mutants", "--in-diff", DIFF])
}

fn require_cargo_mutants() -> Result<(), String> {
    let installed = cargo_command(&["mutants", "--version"])
        .output()
        .is_ok_and(|output| output.stdout == format!("cargo-mutants {VERSION}\n").as_bytes());
    if installed {
        Ok(())
    } else {
        Err(format!(
            "run `cargo install cargo-mutants --version {VERSION} --locked` first"
        ))
    }
}
