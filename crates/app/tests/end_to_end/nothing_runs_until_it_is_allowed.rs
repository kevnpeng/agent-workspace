use crate::driver::{
    Folder, click_text, double_click_text, open_project, press, send, shown, start, type_message,
    unsent_message, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::fs;

const ANSWERS: [&str; 3] = ["Deny", "Allow for this session", "Allow once"];
const ASKING: [&str; 11] = [
    "Ask to run deploy",
    "Run",
    "deploy",
    "waiting",
    "Run\u{a0}",
    "deploy",
    "?",
    "Deny",
    "Allow for this session",
    "Allow once",
    "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with deploy.",
];

#[gpui_kit::test]
async fn a_command_waits_for_the_answer_it_is_given(cx: &mut TestAppContext) {
    let folder = Folder::new("asking");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let mut conversation = Vec::new();
    for (answer, outcome) in [
        ("Deny", &["Run", "deploy", "denied"][..]),
        ("Allow once", &["Ran", "deploy"]),
        ("Allow for this session", &["Ran", "deploy"]),
    ] {
        send("Ask to run deploy", window, cx);
        let asking = [&conversation[..], &ASKING].concat();
        wait_until_shown(&asking, window, cx).await;
        let received = folder.path().join("answer-a");
        assert!(!received.exists());

        click_text(answer, window, cx);
        conversation.push("Ask to run deploy");
        conversation.extend(outcome);
        wait_until_shown(&conversation, window, cx).await;

        let text = fs::read_to_string(&received).expect("it was answered");
        fs::remove_file(received).expect("it was answered");
        let is_for_the_session = text.contains(r#""destination":"session""#);
        assert_eq!(text.contains(r#""behavior":"deny""#), answer == "Deny");
        assert_eq!(is_for_the_session, answer == "Allow for this session");
        assert_eq!(text.contains("/elsewhere"), is_for_the_session);
        assert!(!text.contains("acceptEdits"), "{text}");
        assert!(!text.contains("localSettings"), "{text}");
    }
}

#[gpui_kit::test]
async fn enter_never_answers_for_the_user(cx: &mut TestAppContext) {
    let folder = Folder::new("enter");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask to run deploy", window, cx);
    wait_until_shown(&ASKING, window, cx).await;

    type_message("Wait", window, cx);
    press("enter", window, cx);

    assert_eq!(shown(window, cx), ASKING);
    assert_eq!(unsent_message(window, cx), "Wait");
    assert!(!folder.path().join("answer-a").exists());
}

#[gpui_kit::test]
async fn a_double_click_answers_only_what_was_on_screen(cx: &mut TestAppContext) {
    let folder = Folder::new("three-times");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask three times", window, cx);
    let still_waiting = [
        &["Run", "second", "waiting", "Run", "third", "waiting"][..],
        &["Run\u{a0}"],
    ]
    .concat();
    let first = [
        &["Ask three times", "Run", "first", "waiting"][..],
        &still_waiting,
        &["first", "?"],
        &ANSWERS,
        &[
            "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with first.",
            "2 more requests after this one",
        ],
    ];
    wait_until_shown(&first.concat(), window, cx).await;

    double_click_text("Allow once", window, cx);

    let second = [
        &["Ask three times", "Ran", "first"][..],
        &still_waiting,
        &["second", "?"],
        &ANSWERS,
        &[
            "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with second.",
            "1 more request after this one",
        ],
    ];
    wait_until_shown(&second.concat(), window, cx).await;
    assert!(!folder.path().join("answer-b").exists());
}

#[gpui_kit::test]
async fn a_request_the_app_cannot_show_does_not_hang_the_turn(cx: &mut TestAppContext) {
    let folder = Folder::new("unusual");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask something unusual", window, cx);
    wait_until_shown(&["Ask something unusual", "I'll do without."], window, cx).await;
}

#[gpui_kit::test]
async fn reading_a_file_waits_for_an_answer_too(cx: &mut TestAppContext) {
    let folder = Folder::new("reading");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask to read /elsewhere/a.md", window, cx);
    let asking = [
        &["Ask to read /elsewhere/a.md"][..],
        &["Read", "/elsewhere/a.md", "waiting"],
        &["Read\u{a0}", "/elsewhere/a.md", "?"],
        &["Deny", "Allow once"],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;

    click_text("Deny", window, cx);
    let denied = [
        &["Ask to read /elsewhere/a.md"][..],
        &["Read", "/elsewhere/a.md", "denied"],
    ];
    wait_until_shown(&denied.concat(), window, cx).await;
}

#[gpui_kit::test]
async fn a_question_says_why_it_is_asked(cx: &mut TestAppContext) {
    let folder = Folder::new("searching");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask to search for retries", window, cx);
    let asking = [
        &["Ask to search for retries"][..],
        &["Search", "retries", "waiting"],
        &["Search for\u{a0}", "retries", "?"],
        &["Deny", "Allow once", "Reason: Searches are logged"],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;

    click_text("Deny", window, cx);
    let denied = [
        &["Ask to search for retries"][..],
        &["Search", "retries", "denied"],
    ];
    wait_until_shown(&denied.concat(), window, cx).await;
}

#[gpui_kit::test]
async fn a_question_says_what_leaving_the_sandbox_means(cx: &mut TestAppContext) {
    let folder = Folder::new("settings");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask to leave the sandbox", window, cx);
    let asking = [
        &["Ask to leave the sandbox"][..],
        &["Run", "deploy", "waiting"],
        &["Run\u{a0}", "deploy", "\u{a0}outside the sandbox?"],
        &["Deny", "Allow once"],
        &[
            "The sandbox won't limit which files or sites it can reach. It keeps running in the background.",
        ],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;
}

#[gpui_kit::test]
async fn a_subagent_waits_for_an_answer_too(cx: &mut TestAppContext) {
    let folder = Folder::new("subagent");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask from a subagent", window, cx);
    let asking = [
        &["Ask from a subagent", "Run\u{a0}", "ls", "?"][..],
        &["Deny", "Allow once", "Asked by a subagent"],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;

    click_text("Allow once", window, cx);
    wait_until_shown(&["Ask from a subagent"], window, cx).await;
    assert!(folder.path().join("answer-a").exists());
}

#[gpui_kit::test]
async fn a_long_command_is_shown_in_full_before_it_runs(cx: &mut TestAppContext) {
    let folder = Folder::new("long-command");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask about 1000 folders", window, cx);
    let command = format!("deploy{}", " folder".repeat(1_000));
    let scope = format!(
        "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with {command}."
    );
    let asking = [
        &["Ask about 1000 folders", "Run", &command, "waiting"][..],
        &["Run this command?"],
        &ANSWERS,
        &[&command, &scope],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;
}

#[gpui_kit::test]
async fn a_command_too_long_to_show_says_how_much_is_missing(cx: &mut TestAppContext) {
    let folder = Folder::new("too-long");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask about 3000 folders", window, cx);
    let command = format!("deploy{}", " folder".repeat(3_000));
    let scope = format!(
        "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with {command}."
    );
    let shown_scope: String = scope.chars().take(20_000).collect();
    let asking = [
        &["Ask about 3000 folders", "Run", &command, "waiting"][..],
        &["Run this command?"],
        &ANSWERS,
        &[&command[..20_000], "1006 more characters aren't shown"],
        &[&shown_scope, "1142 more characters aren't shown"],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;
}
