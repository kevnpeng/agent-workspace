use std::{env, ffi::OsString, path::Path, process::Command};

pub fn formatting(root: &Path) -> Result<(), String> {
    run(cargo(root).args(["fmt", "--all", "--check"]))
}

pub fn lints(root: &Path) -> Result<(), String> {
    run(cargo(root)
        .args(["clippy", "--workspace", "--all-targets", "--locked"])
        .env("CARGO_BUILD_WARNINGS", "deny"))
}

pub fn tests(root: &Path) -> Result<(), String> {
    run(cargo(root).args(["test", "--workspace", "--locked"]))
}

fn cargo(root: &Path) -> Command {
    let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo")));
    command.current_dir(root);
    command
}

fn run(command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("couldn't start cargo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}
