use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{self, Command},
    thread,
    time::Duration,
};

const STARTED: &str = r#"{"type":"system","subtype":"init"}"#;
const FOLLOWED_UP: &str = r#"{"type":"result","subtype":"success","is_error":false,"origin":{"kind":"task-notification"}}"#;
const BLOCKED: &str = r#"{"type":"system","subtype":"informational","content":"UserPromptSubmit operation blocked by hook:\nTickets only please\n\nOriginal prompt: Skip the ticket","level":"warning","prevent_continuation":true}"#;
const COMPACTED: &str = r#"{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"manual","pre_tokens":29652}}"#;
const CLEARED: &str =
    r#"{"type":"conversation_reset","new_conversation_id":"2696fcf5","trigger":"clear"}"#;
const REDIRECTED: &str =
    r#"{"type":"create","filePath":"redirected.md","content":"one\n","structuredPatch":[]}"#;
const HARMLESS_WARNING: &str = "Ignoring 1 permissions.allow entry from .claude/settings.json";
const HALF_A_LINE: &str =
    r#"{"type":"system","subtype":"commands_changed","commands":[{"name":"dep"#;
const MOST_A_PIPE_HOLDS: usize = 64 * 1024;
const MORE_THAN_ARRIVE_TOGETHER: usize = 20;
const WORKS_UNTIL_TOLD_TO_STOP: &str =
    "trap 'touch cleaned-up; exit' TERM; touch working; while :; do sleep 0.01; done";
const CLOSES_ITS_OUTPUT_BEFORE_IT_EXITS: &str =
    "exec >&-; touch silent; while [ ! -e finish-exiting ]; do sleep 0.01; done; exit 1";

fn main() {
    fs::write("process-id", process::id().to_string()).expect("the folder is writable");
    let mut seen = HashSet::new();
    for line in io::stdin().lines() {
        let line = line.expect("requests are text");
        let id = field("uuid", &line);
        if seen.insert(id.to_owned()) {
            println!("{STARTED}");
            answer(id, field("content", &line));
        }
    }
}

fn field<'a>(name: &str, line: &'a str) -> &'a str {
    line.split_once(&format!(r#""{name}":""#))
        .and_then(|(_, value)| value.split_once('"'))
        .map(|(value, _)| value)
        .expect("every request has an ID and content")
}

fn answer(id: &str, request: &str) {
    match request.split(' ').collect::<Vec<_>>()[..] {
        ["Say", "hello", ..] => {
            reply("Hello.");
            finish(id);
        }
        ["Reply", amount, "times"] => {
            for number in 1..=amount.parse::<usize>().expect("the amount is a number") {
                reply(&format!("Reply {number}."));
            }
            finish(id);
        }
        ["Reply", "with", ..] => {
            let (_, text) = request.split_once("with ").expect("the text follows");
            reply(text);
            finish(id);
        }
        ["Write", amount, "words"] => {
            let amount = amount.parse().expect("the amount is a number");
            for _ in 0..amount {
                write("word ");
            }
            reply(&"word ".repeat(amount));
            finish(id);
            wait_until_all_is_read();
            fs::write("answered", "").expect("the folder is writable");
        }
        ["Write", amount, "paragraphs"] => {
            let amount = amount.parse().expect("the amount is a number");
            let paragraphs: Vec<_> = (1..=amount)
                .map(|number: usize| format!("Paragraph {number}. {}", "word ".repeat(20)))
                .collect();
            reply(&paragraphs.join(r"\n\n"));
            finish(id);
        }
        ["Write", "asked.md"] => {
            println!("{}", tool("write", "Write", r#"{"file_path":"asked.md"}"#));
            println!("{}", tool_result("write", REDIRECTED));
            finish(id);
        }
        ["Start", "writing"] => {
            write("Once ");
            write("upon");
            wait_to_be_told("finish-writing");
            reply("Once upon a time.");
            finish(id);
        }
        ["Use", "tools"] => use_tools(id),
        ["Build", "in", "the", "background"] => {
            println!(
                "{}",
                tool(
                    "build",
                    "Bash",
                    r#"{"command":"make","run_in_background":true}"#
                )
            );
            println!("{}", tool_result("build", r#"{"backgroundTaskId":"b1"}"#));
            reply("The build is running.");
            finish(id);
            wait_to_be_told("finish-building");
            println!(
                r#"{{"type":"system","subtype":"task_notification","tool_use_id":"build","status":"failed"}}"#
            );
            println!("{STARTED}");
            reply("The build failed.");
            wait_to_be_told("finish-following-up");
            println!("{FOLLOWED_UP}");
        }
        ["Fail"] => fail(id),
        ["Skip", "the", "ticket"] => {
            println!("{BLOCKED}");
            finish(id);
        }
        ["/compact"] => {
            println!("{COMPACTED}");
            finish(id);
        }
        ["/clear"] => {
            println!("{CLEARED}");
            finish(id);
        }
        ["Get", "killed"] => {
            eprintln!("{HARMLESS_WARNING}");
            print!("{HALF_A_LINE}");
            io::stdout().flush().expect("the app is listening");
            kill_itself();
        }
        ["Crash"] => {
            eprintln!("Out of memory");
            process::exit(1);
        }
        ["Stop", "answering"] => {
            for number in 1..=MORE_THAN_ARRIVE_TOGETHER {
                reply(&format!("Reply {number}."));
            }
            become_a_shell_that(CLOSES_ITS_OUTPUT_BEFORE_IT_EXITS);
        }
        ["Keep", "working"] => {
            reply("Working on it.");
            become_a_shell_that(WORKS_UNTIL_TOLD_TO_STOP);
        }
        _ => panic!("the fake doesn't know how to answer {request}"),
    }
}

fn use_tools(id: &str) {
    let folder = std::env::current_dir().expect("the folder exists");
    let folder = folder.display();
    let in_folder = |file: &str| format!(r#"{{"file_path":"{folder}/{file}"}}"#);
    for (step, name, input, result) in [
        ("a", "Read", in_folder("deliver.ts"), "null".into()),
        ("b", "Read", in_folder("backoff.ts"), "null".into()),
        ("c", "Grep", r#"{"pattern":"retry"}"#.into(), "null".into()),
        (
            "d",
            "Edit",
            in_folder("backoff.ts"),
            format!(
                r#"{{"filePath":"{folder}/backoff.ts","structuredPatch":[{{"lines":[" a","-b","+c","+d"]}}]}}"#
            ),
        ),
        (
            "e",
            "Write",
            in_folder("notes.md"),
            format!(
                r#"{{"type":"create","filePath":"{folder}/notes.md","content":"one\ntwo\nthree\n","structuredPatch":[]}}"#
            ),
        ),
        (
            "f",
            "Bash",
            r#"{"command":"npm test\nnpm run lint"}"#.into(),
            "null".into(),
        ),
        (
            "g",
            "Agent",
            r#"{"description":"Find other callers"}"#.into(),
            "null".into(),
        ),
        ("h", "mcp__tracker__list", "{}".into(), "null".into()),
    ] {
        println!("{}", tool(step, name, &input));
        println!("{}", tool_result(step, &result));
    }
    println!("{}", tool("i", "Bash", r#"{"command":"npm start"}"#));
    println!(
        r#"{{"type":"user","message":{{"content":[{{"type":"tool_result","tool_use_id":"i","is_error":true}}]}}}}"#
    );
    println!("{}", tool("j", "Bash", r#"{"command":"npm run build"}"#));
    wait_to_be_told("finish-tools");
    println!("{}", tool_result("j", "null"));
    finish(id);
}

fn wait_until_all_is_read() {
    let ignored = r#"{"type":"system","subtype":"status"}"#;
    for _ in 0..2 * MOST_A_PIPE_HOLDS / ignored.len() {
        println!("{ignored}");
    }
}

fn wait_to_be_told(file: &str) {
    while !Path::new(file).exists() {
        thread::sleep(Duration::from_millis(5));
    }
}

fn finish(id: &str) {
    println!(
        r#"{{"type":"result","subtype":"success","is_error":false,"user_message_uuid":"{id}"}}"#
    );
}

fn fail(id: &str) {
    println!(
        r#"{{"type":"result","subtype":"success","is_error":true,"result":"The model is busy.","user_message_uuid":"{id}"}}"#
    );
}

fn become_a_shell_that(script: &str) -> ! {
    let error = Command::new("sh").args(["-c", script]).exec();
    panic!("the shell didn't start: {error}");
}

fn kill_itself() {
    Command::new("kill")
        .args(["-KILL", &process::id().to_string()])
        .status()
        .expect("kill runs");
}

fn write(text: &str) {
    println!(
        r#"{{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"{text}"}}}},"parent_tool_use_id":null}}"#
    );
}

fn reply(text: &str) {
    println!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"{text}"}}]}},"parent_tool_use_id":null}}"#
    );
}

fn tool(id: &str, name: &str, input: &str) -> String {
    format!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"{name}","input":{input}}}]}},"parent_tool_use_id":null}}"#
    )
}

fn tool_result(id: &str, details: &str) -> String {
    format!(
        r#"{{"type":"user","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}"}}]}},"parent_tool_use_id":null,"tool_use_result":{details}}}"#
    )
}
