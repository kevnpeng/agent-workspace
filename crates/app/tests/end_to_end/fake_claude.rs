use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    os::unix::process::CommandExt,
    process::{self, Command},
};

const STARTED: &str = r#"{"type":"system","subtype":"init"}"#;
const FOLLOWED_UP: &str = r#"{"type":"result","subtype":"success","is_error":false,"origin":{"kind":"task-notification"}}"#;
const BLOCKED: &str = r#"{"type":"system","subtype":"informational","content":"UserPromptSubmit operation blocked by hook:\nTickets only please\n\nOriginal prompt: Skip the ticket","level":"warning","prevent_continuation":true}"#;
const HARMLESS_WARNING: &str = "Ignoring 1 permissions.allow entry from .claude/settings.json";
const HALF_A_LINE: &str =
    r#"{"type":"system","subtype":"commands_changed","commands":[{"name":"dep"#;
const WORK_UNTIL_TOLD_TO_STOP: &str =
    "trap 'touch cleaned-up; exit' TERM; touch working; while :; do sleep 0.01; done";

fn main() {
    fs::write("process-id", process::id().to_string()).expect("the folder is writable");
    let mut seen = HashSet::new();
    for line in io::stdin().lines() {
        let request = line.expect("requests are text");
        let id = message_id(&request).to_owned();
        if !seen.insert(id.clone()) {
            continue;
        }
        println!("{STARTED}");
        if request.contains("Say hello") {
            reply("Hello.");
            answer(&id);
        } else if request.contains("Build in the background") {
            reply("The build is running.");
            answer(&id);
            println!("{STARTED}");
            reply("The build passed.");
            println!("{FOLLOWED_UP}");
        } else if request.contains("Fail") {
            fail(&id);
        } else if request.contains("Skip the ticket") {
            println!("{BLOCKED}");
            answer(&id);
        } else if request.contains("Get killed") {
            eprintln!("{HARMLESS_WARNING}");
            print!("{HALF_A_LINE}");
            io::stdout().flush().expect("the app is listening");
            kill_itself();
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

fn message_id(request: &str) -> &str {
    request
        .split_once(r#""uuid":""#)
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(id, _)| id)
        .expect("every message has an ID")
}

fn answer(id: &str) {
    println!(
        r#"{{"type":"result","subtype":"success","is_error":false,"user_message_uuid":"{id}"}}"#
    );
}

fn fail(id: &str) {
    println!(
        r#"{{"type":"result","subtype":"success","is_error":true,"result":"The model is busy.","user_message_uuid":"{id}"}}"#
    );
}

fn kill_itself() {
    Command::new("kill")
        .args(["-KILL", &process::id().to_string()])
        .status()
        .expect("kill runs");
}

fn reply(text: &str) {
    println!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"{text}"}}]}},"parent_tool_use_id":null}}"#
    );
}
