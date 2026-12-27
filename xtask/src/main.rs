mod claude;
mod comments;
mod dependencies;
mod drive;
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
    let task = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["check"] => check,
        ["claude"] => claude::record,
        ["drive"] => drive::drive,
        _ => {
            eprintln!("Usage: cargo xtask check | claude | drive");
            return ExitCode::FAILURE;
        }
    };
    let xtask = env::var_os("CARGO_MANIFEST_DIR").expect("run this with `cargo xtask`");
    env::set_current_dir(Path::new(&xtask).join("..")).expect("the repository is readable");
    match task() {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn check() -> Result<(), String> {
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
    if let Some(reminder) = claude::reminder() {
        println!("note    {reminder}");
    }
    if results.iter().all(|(_, result)| result.is_ok()) {
        Ok(())
    } else {
        Err("Some checks failed.".into())
    }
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
