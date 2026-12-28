mod output;
mod session;

use output::{
    announce_background_tasks, announce_turn, ask, fail, failed_result, finish, reply, stop, tool,
    tool_result, write,
};
use session::{Session, argument};
use std::{
    collections::HashSet,
    env, fs,
    io::{self, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{self, Command},
    thread,
    time::Duration,
};

const FOLLOWED_UP: &str = r#"{"type":"result","subtype":"success","is_error":false,"origin":{"kind":"task-notification"}}"#;
const BLOCKED: &str = r#"{"type":"system","subtype":"informational","content":"UserPromptSubmit operation blocked by hook:\nTickets only please\n\nOriginal prompt: Skip the ticket","level":"warning","prevent_continuation":true,"prompt_submit_outcome":{"kind":"blocked_by_hook","reason":"Tickets only please"}}"#;
const COMPACTED: &str = r#"{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"manual","pre_tokens":29652}}"#;
const CLEARED: &str =
    r#"{"type":"conversation_reset","new_conversation_id":"2696fcf5","trigger":"clear"}"#;
const REDIRECTED: &str =
    r#"{"type":"create","filePath":"redirected.md","content":"one\n","structuredPatch":[]}"#;
const LEAVES_THE_SANDBOX: &str =
    r#""decision_reason":"dangerouslyDisableSandbox","decision_reason_type":"sandboxOverride""#;
const HOOK_REASON: &str =
    r#""decision_reason":"Searches are logged","decision_reason_type":"hook""#;
const HARMLESS_WARNING: &str = "Ignoring 1 permissions.allow entry from .claude/settings.json";
const HALF_A_LINE: &str =
    r#"{"type":"system","subtype":"commands_changed","commands":[{"name":"dep"#;
const MOST_A_PIPE_HOLDS: usize = 64 * 1024;
const MORE_THAN_ARRIVE_TOGETHER: usize = 20;
const WORKS_UNTIL_TOLD_TO_STOP: &str =
    "trap 'touch cleaned-up; exit' TERM; touch working; while :; do sleep 0.01; done";
const STOPS_WHEN_TOLD_TWICE: &str = "trap 'touch told-once; trap - TERM' TERM; touch working; while [ -e working ]; do sleep 0.01; done";
const CLOSES_ITS_OUTPUT_BEFORE_IT_EXITS: &str =
    "exec >&-; touch silent; while [ ! -e finish-exiting ]; do sleep 0.01; done; exit 1";

fn main() {
    let worktree = env::current_dir().expect("the worktree exists");
    go_to_the_project_of(&worktree);
    fs::write("worked-in", worktree.as_os_str().as_encoded_bytes())
        .expect("the folder is writable");
    fs::write("process-id", process::id().to_string()).expect("the folder is writable");
    let settings = argument("--settings").unwrap_or_default();
    fs::write("settings", settings).expect("the folder is writable");
    let mut session = Session::open(worktree);
    let mut seen = HashSet::new();
    while let Some(line) = next_line() {
        let id = field("uuid", &line);
        if seen.insert(id.to_owned()) {
            let request = field("content", &line);
            if request == "/clear" {
                println!("{CLEARED}");
                session.clear();
                announce_background_tasks("[]");
            } else {
                session.remember(request);
            }
            if request == "Take a while" {
                wait_to_be_told("start-answering");
            }
            announce_turn(session.id());
            answer(id, request, &session);
        }
    }
}

fn go_to_the_project_of(worktree: &Path) {
    let link = fs::read_to_string(worktree.join(".git")).expect("it is a worktree");
    let link = link.trim_end().strip_prefix("gitdir: ");
    let project = link.and_then(|own_data| Path::new(own_data).ancestors().nth(3));
    env::set_current_dir(project.expect("it has a project")).expect("the project exists");
}

fn next_line() -> Option<String> {
    let line = io::stdin().lines().next()?;
    Some(line.expect("requests are text"))
}

fn field<'a>(name: &str, line: &'a str) -> &'a str {
    line.split_once(&format!(r#""{name}":""#))
        .and_then(|(_, value)| value.split_once('"'))
        .map(|(value, _)| value)
        .expect("every request has an ID and content")
}

fn answer(id: &str, request: &str, session: &Session) {
    if let Some(request) = request.strip_suffix(" when told") {
        wait_to_be_told("told");
        return answer(id, request, session);
    }
    match request.split(' ').collect::<Vec<_>>()[..] {
        ["Say", "hello", ..] | ["Take", "a", "while"] => {
            reply("Hello.");
            finish(id);
        }
        ["Repeat", "what", "I", "said"] => {
            reply(match session.earlier_requests().trim_end() {
                "" => "Nothing.",
                earlier => earlier,
            });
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
        ["Use", "tools"] => use_tools(id, session.worktree()),
        ["Build", "in", "the", "background"] => {
            println!(
                "{}",
                tool(
                    "build",
                    "Bash",
                    r#"{"command":"make","run_in_background":true}"#
                )
            );
            announce_background_tasks(r#"[{"task_id":"b1"}]"#);
            println!("{}", tool_result("build", r#"{"backgroundTaskId":"b1"}"#));
            reply("The build is running.");
            finish(id);
            wait_to_be_told("finish-building");
            println!(
                r#"{{"type":"system","subtype":"task_notification","tool_use_id":"build","status":"failed"}}"#
            );
            announce_background_tasks("[]");
            announce_turn(session.id());
            reply("The build failed.");
            wait_to_be_told("finish-following-up");
            println!("{FOLLOWED_UP}");
        }
        ["Watch", "for", "changes"] => {
            announce_background_tasks(r#"[{"task_id":"w1"}]"#);
            reply("Watching.");
            finish(id);
            wait_to_be_told("finish-watching");
            announce_background_tasks("[]");
        }
        ["Send", "nothing", "readable"] => {
            println!("{}", tool("a", "Read", r#"{"file_path":"deliver.ts"}"#));
            println!("{}", tool("b", "Bash", r#"{"command":"npm test"}"#));
            println!("{}", tool("c", "Read", r#"{"file_path":"backoff.ts"}"#));
            println!("{}", tool("d", "Grep", r#"{"pattern":"retry"}"#));
            ask_to_run("e", "deploy");
            wait_to_be_told("finish-the-turn");
            println!(r#"{{"type":"user","message":7}}"#);
            println!(r#"{{"type":"control_cancel_request","request_id":7}}"#);
            reply("All 40 tests pass.");
            finish(id);
        }
        ["Ask", "to", "run", ..] => {
            let (_, command) = request.split_once("run ").expect("a command follows");
            ask_to_run("a", command);
            finish_asking(&["a"], id);
        }
        ["Ask", "to", "leave", "the", "sandbox"] => {
            let input =
                r#"{"command":"deploy","dangerouslyDisableSandbox":true,"run_in_background":true}"#;
            println!("{}", tool("a", "Bash", input));
            ask("a", "Bash", input, LEAVES_THE_SANDBOX);
            finish_asking(&["a"], id);
        }
        ["Ask", "about", amount, "folders"] => {
            let amount = amount.parse().expect("the amount is a number");
            ask_to_run("a", &format!("deploy{}", " folder".repeat(amount)));
            finish_asking(&["a"], id);
        }
        ["Ask", "to", "read", file] => {
            let input = format!(r#"{{"file_path":"{file}"}}"#);
            println!("{}", tool("a", "Read", &input));
            ask("a", "Read", &input, r#""permission_suggestions":[]"#);
            finish_asking(&["a"], id);
        }
        ["Ask", "to", "search", "for", query] => {
            let input = format!(r#"{{"query":"{query}"}}"#);
            println!("{}", tool("a", "WebSearch", &input));
            ask("a", "WebSearch", &input, HOOK_REASON);
            finish_asking(&["a"], id);
        }
        ["Ask", "from", "a", "subagent"] => {
            ask("a", "Bash", r#"{"command":"ls"}"#, r#""agent_id":"a5f3""#);
            finish_asking(&["a"], id);
        }
        ["Ask", "three", "times"] => {
            ask_to_run("a", "first");
            ask_to_run("b", "second");
            ask_to_run("c", "third");
            finish_asking(&["a", "b", "c"], id);
        }
        ["Ask", "something", "unusual"] => {
            println!(
                r#"{{"type":"control_request","request_id":"unusual","request":{{"subtype":"elicitation"}}}}"#
            );
            let answer = next_line().expect("the request is refused");
            assert!(answer.contains(r#""subtype":"error","request_id":"unusual""#));
            reply("I'll do without.");
            finish(id);
        }
        ["Work", "until", "stopped"] => {
            write("Once ");
            let order = next_line().expect("the turn is stopped");
            assert!(is_an_order_to_stop(&order), "{order}");
            stop(id);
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
        ["/clear"] => finish(id),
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
        ["Finish", "but", "linger"] => {
            reply("Working on it.");
            finish(id);
            become_a_shell_that(STOPS_WHEN_TOLD_TWICE);
        }
        _ => panic!("the fake doesn't know how to answer {request}"),
    }
}

fn ask_to_run(step: &str, command: &str) {
    let input = format!(r#"{{"command":"{command}"}}"#);
    let suggestions = format!(
        r#""permission_suggestions":[{{"type":"addRules","rules":[{{"toolName":"Bash","ruleContent":"{command} *"}}],"behavior":"allow","destination":"localSettings"}},{{"type":"addDirectories","directories":["/elsewhere"],"destination":"session"}},{{"type":"setMode","mode":"acceptEdits","destination":"session"}}]"#
    );
    println!("{}", tool(step, "Bash", &input));
    ask(step, "Bash", &input, &suggestions);
}

fn finish_asking(steps: &[&str], id: &str) {
    for (index, step) in steps.iter().enumerate() {
        let answer = next_line().expect("an answer arrives");
        if is_an_order_to_stop(&answer) {
            for step in &steps[index..] {
                println!(r#"{{"type":"control_cancel_request","request_id":"ask-{step}"}}"#);
                let stopped = r#""non_execution_kind":"user-rejected""#;
                println!("{}", failed_result(step, stopped));
            }
            return stop(id);
        }
        assert!(answer.contains(&format!(r#""request_id":"ask-{step}""#)));
        fs::write(format!("answer-{step}"), &answer).expect("the folder is writable");
        if answer.contains(r#""behavior":"allow""#) {
            println!("{}", tool_result(step, "null"));
        } else {
            let denied = r#""non_execution_kind":"permission-rule","permission_decision":{"decision":"reject","source":"user_reject"}"#;
            println!("{}", failed_result(step, denied));
        }
    }
    finish(id);
}

fn is_an_order_to_stop(line: &str) -> bool {
    line.contains(r#""subtype":"interrupt""#)
}

fn use_tools(id: &str, worktree: &Path) {
    let folder = worktree.display();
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
    println!("{}", failed_result("i", r#""call_ended":null"#));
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
