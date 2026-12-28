use crate::{project_files, report};
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

const ALLOWED: [(&str, &[&str]); 6] = [
    (
        "agent-core",
        &["platform", "providers", "rusqlite", "session-model"],
    ),
    (
        "app",
        &[
            "agent-core",
            "gpui-kit",
            "platform",
            "providers",
            "session-model",
        ],
    ),
    ("platform", &[]),
    (
        "providers",
        &["platform", "serde", "serde_json", "session-model", "tokio"],
    ),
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
    problems.extend(missing_crates(&lockfile));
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

fn missing_crates(lockfile: &str) -> Vec<String> {
    ALLOWED
        .iter()
        .filter(|(name, _)| our_crates(lockfile).all(|ours| ours.name != *name))
        .map(|(name, _)| {
            format!(
                "{name}: add this crate to the workspace, or remove it from `dependencies::ALLOWED`"
            )
        })
        .collect()
}

fn crates_outside_the_workspace(lockfile: &str, files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .filter(|path| path.file_name() == Some(OsStr::new("Cargo.toml")))
        .filter(|path| *path != Path::new("Cargo.toml"))
        .filter(|path| our_crates(lockfile).all(|ours| **path != manifest(ours.name)))
        .map(|path| {
            format!(
                "{}: put this crate in the workspace, in `crates` under its own name",
                path.display()
            )
        })
        .collect()
}

fn manifest(crate_name: &str) -> PathBuf {
    match crate_name {
        "xtask" => PathBuf::from("xtask/Cargo.toml"),
        name => PathBuf::from(format!("crates/{name}/Cargo.toml")),
    }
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
 "gpui-kit",
 "platform",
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
                format!("agent-core can't depend on gpui-kit. {allow}"),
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
    fn every_allowed_crate_exists() {
        let fix = "add this crate to the workspace, or remove it from `dependencies::ALLOWED`";
        assert_eq!(
            missing_crates(LOCKFILE),
            [
                format!("app: {fix}"),
                format!("providers: {fix}"),
                format!("session-model: {fix}"),
            ]
        );
    }

    #[test]
    fn every_crate_is_in_the_workspace_under_its_own_name() {
        let files = [
            "Cargo.toml",
            "crates/another/Cargo.toml",
            "crates/platform/Cargo.toml",
            "crates/platform/platform/Cargo.toml",
            "crates/providers/Cargo.toml",
            "platform/Cargo.toml",
            "tools/platform/Cargo.toml",
            "xtask/Cargo.toml",
        ]
        .map(PathBuf::from);
        let fix = "put this crate in the workspace, in `crates` under its own name";
        assert_eq!(
            crates_outside_the_workspace(LOCKFILE, &files),
            [
                format!("crates/platform/platform/Cargo.toml: {fix}"),
                format!("crates/providers/Cargo.toml: {fix}"),
                format!("platform/Cargo.toml: {fix}"),
                format!("tools/platform/Cargo.toml: {fix}"),
            ]
        );
    }
}
