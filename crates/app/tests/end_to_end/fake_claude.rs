use std::{
    fs, io,
    os::unix::process::CommandExt,
    process::{self, Command},
};

const STARTED: &str = r#"{"type":"system","subtype":"init"}"#;
const ANSWERED: &str = r#"{"type":"result","subtype":"success","is_error":false}"#;
const FOLLOWED_UP: &str = r#"{"type":"result","subtype":"success","is_error":false,"origin":{"kind":"task-notification"}}"#;
const FAILED: &str =
    r#"{"type":"result","subtype":"success","is_error":true,"result":"The model is busy."}"#;
const WORK_UNTIL_TOLD_TO_STOP: &str =
    "trap 'touch cleaned-up; exit' TERM; touch working; while :; do sleep 0.01; done";

fn main() {
    fs::write("process-id", process::id().to_string()).expect("the folder is writable");
    for line in io::stdin().lines() {
        let request = line.expect("requests are text");
        println!("{STARTED}");
        if request.contains("Say hello") {
            reply("Hello.");
            println!("{ANSWERED}");
        } else if request.contains("Build in the background") {
            reply("The build is running.");
            println!("{ANSWERED}");
            println!("{STARTED}");
            reply("The build passed.");
            println!("{FOLLOWED_UP}");
        } else if request.contains("Fail") {
            println!("{FAILED}");
        } else if request.contains("Crash") {
            eprintln!("Out of memory");
            process::exit(1);
        } else if request.contains("Keep working") {
            reply("Working on it.");
            let error = Command::new("sh")
                .args(["-c", WORK_UNTIL_TOLD_TO_STOP])
                .exec();
            panic!("the shell didn't start: {error}");
        } else {
            panic!("the fake doesn't know how to answer {request}");
        }
    }
}

fn reply(text: &str) {
    println!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"{text}"}}]}},"parent_tool_use_id":null}}"#
    );
}
