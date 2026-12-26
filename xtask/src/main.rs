mod comments;
mod dependencies;
mod naming;
mod project_files;
mod provider_names;
mod shared_lints;
mod source_rules;
mod tokens;

use std::{
    env,
    path::Path,
    process::{Command, ExitCode},
};

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if arguments != ["check"] {
        eprintln!("Usage: cargo xtask check");
        return ExitCode::FAILURE;
    }
    let xtask = env::var_os("CARGO_MANIFEST_DIR").expect("run this with `cargo xtask`");
    env::set_current_dir(Path::new(&xtask).join("..")).expect("the repository is readable");
    if check() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn check() -> bool {
    let results = [
        ("source rules", source_rules::check()),
        ("dependencies", dependencies::check()),
        ("formatting", cargo(&["fmt", "--all", "--check"])),
        ("build", cargo(&["check", "--workspace", "--locked"])),
        (
            "lints",
            cargo(&[
                "clippy",
                "--workspace",
                "--all-targets",
                "--all-features",
                "--locked",
                "--config",
                "build.warnings = 'deny'",
            ]),
        ),
        ("tests", cargo(&["test", "--workspace", "--locked"])),
    ];
    println!();
    for (name, result) in &results {
        match result {
            Ok(()) => println!("ok      {name}"),
            Err(reason) => println!("FAILED  {name}: {reason}"),
        }
    }
    results.iter().all(|(_, result)| result.is_ok())
}

fn cargo(arguments: &[&str]) -> Result<(), String> {
    let cargo = env::var_os("CARGO").expect("run this with `cargo xtask`");
    let status = Command::new(cargo)
        .args(arguments)
        .status()
        .map_err(|error| format!("couldn't start cargo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}

fn report(problems: &[String]) -> Result<(), String> {
    for problem in problems {
        eprintln!("{problem}");
    }
    match problems.len() {
        0 => Ok(()),
        count => Err(format!("{count} to fix")),
    }
}
