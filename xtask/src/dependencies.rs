use crate::{project_files, report};
use std::{ffi::OsStr, fs, path::PathBuf};

const ALLOWED: [(&str, &[&str]); 5] = [
    ("agent-core", &["platform", "session-model"]),
    ("platform", &[]),
    ("providers", &["platform", "session-model"]),
    ("session-model", &[]),
    ("xtask", &[]),
];

struct Crate<'a> {
    name: &'a str,
    dependencies: Vec<&'a str>,
}

pub fn check() -> Result<(), String> {
    let lockfile = fs::read_to_string("Cargo.lock")
        .map_err(|error| format!("couldn't read Cargo.lock: {error}"))?;
    let mut problems = forbidden_dependencies(&lockfile);
    problems.extend(outside_packages_with_our_names(&lockfile));
    problems.extend(crates_outside_the_workspace(
        &lockfile,
        &project_files::list()?,
    ));
    report(&problems)
}

fn forbidden_dependencies(lockfile: &str) -> Vec<String> {
    our_crates(lockfile)
        .flat_map(|Crate { name, dependencies }| {
            match ALLOWED.iter().find(|(crate_name, _)| *crate_name == name) {
                Some((_, allowed)) => dependencies
                    .into_iter()
                    .filter(|dependency| !allowed.contains(dependency))
                    .map(|dependency| {
                        format!(
                            "{name} can't depend on {dependency}. Ask the user before allowing it in xtask/src/dependencies.rs"
                        )
                    })
                    .collect(),
                None => vec![format!("{name}: add this crate to `dependencies::ALLOWED`")],
            }
        })
        .collect()
}

fn outside_packages_with_our_names(lockfile: &str) -> Vec<String> {
    ALLOWED
        .iter()
        .filter(|(name, _)| lockfile.matches(&format!("\nname = \"{name}\"\n")).count() > 1)
        .map(|(name, _)| format!("{name}: depend on our own crate, not another with its name"))
        .collect()
}

fn crates_outside_the_workspace(lockfile: &str, files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .filter(|path| path.file_name() == Some(OsStr::new("Cargo.toml")))
        .filter_map(|path| {
            path.parent()?
                .file_name()?
                .to_str()
                .map(|name| (path, name))
        })
        .filter(|(_, name)| our_crates(lockfile).all(|ours| ours.name != *name))
        .map(|(path, _)| {
            format!(
                "{}: add this crate to the workspace, under its folder's name",
                path.display()
            )
        })
        .collect()
}

fn our_crates(lockfile: &str) -> impl Iterator<Item = Crate<'_>> {
    lockfile
        .split("[[")
        .filter_map(|table| table.strip_prefix("package]]\nname = \""))
        .filter(|package| !package.contains("\nsource = "))
        .map(|package| {
            let (name, details) = package.split_once('"').expect("Cargo closes the name");
            let dependencies = details
                .split_once("\ndependencies = ")
                .map_or("", |(_, list)| list)
                .split('"')
                .skip(1)
                .step_by(2)
                .filter_map(|dependency| dependency.split(' ').next())
                .collect();
            Crate { name, dependencies }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCKFILE: &str = r#"version = 4

[[package]]
name = "agent-core"
version = "0.0.0"
dependencies = [
 "platform",
 "providers",
]

[[package]]
name = "another"
version = "0.0.0"

[[package]]
name = "platform"
version = "0.0.0"
dependencies = ["libc 0.2.1"]

[[package]]
name = "platform"
version = "1.0.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = [
 "serde",
]

[[package]]
name = "xtask"
version = "0.0.0"
dependencies = [
 "serde",
]

[[patch.unused]]
name = "zzz"
version = "0.0.0"
source = "git+https://example.com/zzz"
"#;

    #[test]
    fn our_crates_only_depend_on_what_is_allowed() {
        let allow = "Ask the user before allowing it in xtask/src/dependencies.rs";
        assert_eq!(
            forbidden_dependencies(LOCKFILE),
            [
                format!("agent-core can't depend on providers. {allow}"),
                "another: add this crate to `dependencies::ALLOWED`".into(),
                format!("platform can't depend on libc. {allow}"),
                format!("xtask can't depend on serde. {allow}"),
            ]
        );
    }

    #[test]
    fn outside_packages_cannot_stand_in_for_our_crates() {
        assert_eq!(
            outside_packages_with_our_names(LOCKFILE),
            ["platform: depend on our own crate, not another with its name"]
        );
    }

    #[test]
    fn every_crate_is_in_the_workspace() {
        let files = [
            "Cargo.toml",
            "crates/platform/Cargo.toml",
            "fuzz/Cargo.toml",
        ]
        .map(PathBuf::from);
        assert_eq!(
            crates_outside_the_workspace(LOCKFILE, &files),
            ["fuzz/Cargo.toml: add this crate to the workspace, under its folder's name"]
        );
    }
}
