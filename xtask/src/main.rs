mod cargo_steps;
mod comments;
mod naming;
mod project_files;
mod rust_tokens;
mod source_rules;

use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if arguments != ["check"] {
        eprintln!("Usage: cargo xtask check");
        return ExitCode::FAILURE;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits in the repository root");
    if check(root) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn check(root: &Path) -> bool {
    let results = [
        ("source rules", source_rules::check(root)),
        ("formatting", cargo_steps::formatting(root)),
        ("lints", cargo_steps::lints(root)),
        ("tests", cargo_steps::tests(root)),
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
