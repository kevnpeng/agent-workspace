use crate::cargo;
use std::{fs, process::Command};

const RECORDINGS: &str = "crates/providers/tests/recordings";
const VERSION_FIELD: &str = "\"claude_code_version\":\"";

pub fn record() -> Result<(), String> {
    cargo(&[
        "test",
        "--package",
        "providers",
        "--locked",
        "--test",
        "recorded_sessions",
        "--",
        "--exact",
        "record",
        "--ignored",
        "--nocapture",
    ])?;
    cargo(&["test", "--package", "providers", "--locked"])
        .map_err(|error| format!("the tests don't pass with the new recordings: {error}"))
}

pub fn reminder() -> Option<String> {
    let output = Command::new("claude").arg("--version").output().ok()?;
    let installed = String::from_utf8(output.stdout).ok()?;
    fs::read_dir(RECORDINGS)
        .ok()?
        .filter_map(|file| fs::read_to_string(file.ok()?.path()).ok())
        .find_map(|recording| outdated(&installed, &recording))
}

fn outdated(installed: &str, recording: &str) -> Option<String> {
    let installed = installed.split_whitespace().next()?;
    let (_, rest) = recording.split_once(VERSION_FIELD)?;
    let (recorded, _) = rest.split_once('"')?;
    (installed != recorded).then(|| {
        format!(
            "Claude Code {installed} is installed, but the recordings are from {recorded}. Run `cargo xtask claude`."
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recordings_from_another_version_are_outdated() {
        let recording = r#"{"type":"system","claude_code_version":"2.1.352","cwd":"/"}"#;
        assert_eq!(outdated("2.1.352 (Claude Code)\n", recording), None);
        assert_eq!(
            outdated("2.1.358 (Claude Code)\n", recording).as_deref(),
            Some(
                "Claude Code 2.1.358 is installed, but the recordings are from 2.1.352. Run `cargo xtask claude`."
            )
        );
        assert_eq!(outdated("", recording), None);
    }
}
