use crate::{
    cargo, cargo_command,
    project_files::Syntax,
    report,
    tokens::{self, Kind},
};
use std::fs;

const SETTINGS: &str = "clippy.toml";
const CLIPPY: [&str; 7] = [
    "clippy",
    "--workspace",
    "--all-targets",
    "--all-features",
    "--locked",
    "--config",
    "build.warnings = 'deny'",
];

pub fn check() -> Result<(), String> {
    let read =
        |path| fs::read_to_string(path).map_err(|error| format!("couldn't read {path}: {error}"));
    report(&bans_clippy_skips_silently(
        &read(SETTINGS)?,
        &read("Cargo.lock")?,
    ))?;
    cargo(&CLIPPY)?;
    let repeated = cargo_command(&CLIPPY)
        .output()
        .map_err(|error| format!("couldn't start cargo: {error}"))?;
    if String::from_utf8_lossy(&repeated.stderr).contains(&format!("{SETTINGS}:")) {
        Err(format!(
            "fix the warning about {SETTINGS}. Clippy ignores that setting"
        ))
    } else {
        Ok(())
    }
}

fn bans_clippy_skips_silently(settings: &str, lockfile: &str) -> Vec<String> {
    let packages = lockfile.replace('-', "_");
    let unknown_crates = tokens::tokens(Syntax::Toml, settings)
        .into_iter()
        .filter(|token| token.kind == Kind::Literal && !token.text.contains(' '))
        .filter_map(|token| token.text.trim_matches(['"', '\'']).split_once("::"))
        .map(|(name, _)| name)
        .filter(|name| *name != "std" && !packages.contains(&format!("\nname = \"{name}\"\n")))
        .map(|name| format!("{SETTINGS}: no crate is called `{name}`, so its ban does nothing"));
    let hidden = settings
        .contains("allow-invalid")
        .then(|| format!("{SETTINGS}: remove `allow-invalid`. It hides bans that do nothing"));
    unknown_crates.chain(hidden).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bans_need_a_crate_that_exists() {
        let lockfile = "[[package]]\nname = \"async-channel\"\n\n[[package]]\nname = \"tokio\"\n";
        for (settings, problems) in [
            ("{ path = \"std::thread::spawn\" }", 0),
            ("{ path = \"async_channel::unbounded\" }", 0),
            (
                "{ path = \"tokio::spawn\" },\n{ path = \"tokoi::spawn\" }",
                1,
            ),
            ("{ path = \"toki::spawn\" }", 1),
            ("[\"tokio::spawn\", 'sdt::thread::spawn']", 1),
            (
                "{ path = \"std::thread::spawn\", reason = \"use a::b instead\" }",
                0,
            ),
            ("{ path = \"std::thread::spwn\", allow-invalid = true }", 1),
        ] {
            let found = bans_clippy_skips_silently(settings, lockfile);
            assert_eq!(found.len(), problems, "{settings}: {found:?}");
        }
    }
}
