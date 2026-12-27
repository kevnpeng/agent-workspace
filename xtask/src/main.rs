mod ci_steps;
mod claude;
mod comments;
mod dependencies;
mod drive;
mod lints;
mod mutants;
mod naming;
mod project_files;
mod provider_names;
mod shared_lints;
mod source_rules;
mod standard_library;
mod tokens;

use std::{
    env,
    path::Path,
    process::{Command, ExitCode},
    slice,
};

type Check = (&'static str, fn() -> Result<(), String>);

const CHECKS: [Check; 6] = [
    ("source-rules", source_rules::check),
    ("dependencies", dependencies::check),
    ("formatting", || cargo(&["fmt", "--all", "--check"])),
    ("compile", || cargo(&["check", "--workspace", "--locked"])),
    ("lints", lints::check),
    ("tests", || cargo(&["test", "--workspace", "--locked"])),
];

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let xtask = env::var_os("CARGO_MANIFEST_DIR").expect("run this with `cargo xtask`");
    env::set_current_dir(Path::new(&xtask).join("..")).expect("the repository is readable");
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[&str]) -> Result<(), String> {
    match arguments {
        ["check"] => check(&CHECKS),
        ["check", name] => match CHECKS.iter().find(|(known, _)| known == name) {
            Some(found) => check(slice::from_ref(found)),
            None => Err(format!(
                "There's no check called `{name}`. The checks are: {}",
                CHECKS.map(|(known, _)| known).join(", ")
            )),
        },
        ["claude"] => claude::record(),
        ["drive"] => drive::drive(),
        ["mutants"] => mutants::run(),
        _ => Err("Usage: cargo xtask check [name] | claude | drive | mutants".into()),
    }
}

fn check(checks: &[Check]) -> Result<(), String> {
    let results: Vec<_> = checks.iter().map(|(name, run)| (name, run())).collect();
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
    let status = cargo_command(arguments)
        .status()
        .map_err(|error| format!("couldn't start cargo: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(status.to_string())
    }
}

fn cargo_command(arguments: &[&str]) -> Command {
    let cargo = env::var_os("CARGO").expect("run this with `cargo xtask`");
    let mut command = Command::new(cargo);
    command.args(arguments);
    command
}

fn git(arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(arguments)
        .output()
        .map_err(|error| format!("couldn't start git: {error}"))?;
    if output.status.success() {
        String::from_utf8(output.stdout).map_err(|error| error.to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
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
