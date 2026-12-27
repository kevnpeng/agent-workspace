use crate::driver::{
    Folder, click_text, is_running, open_folder, send, shown, start, wait_until, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::{fs, time::Duration};

const RESTS_AFTER: Duration = Duration::from_secs(2 * 60);
const ALMOST_RESTING: Duration = Duration::from_secs(2 * 60 - 1);
const HOUR: Duration = Duration::from_secs(60 * 60);
const AGENTS_TO_END: &str = "SELECT count(process_id) FROM session";
const GREETED: [&str; 2] = ["Say hello", "Hello."];
const ASKING: [&str; 11] = [
    "Ask to run make",
    "Run",
    "make",
    "waiting",
    "Run\u{a0}",
    "make",
    "?",
    "Deny",
    "Allow for this session",
    "Allow once",
    "For this session: run make *, treat /elsewhere as part of the project",
];

#[gpui_kit::test]
async fn an_idle_agent_is_stopped_and_the_next_message_goes_on(cx: &mut TestAppContext) {
    let folder = Folder::new("resting");
    let window = start(&folder, cx);
    open_folder(window, &folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&GREETED, window, cx).await;
    let agent = agent(&folder);
    let saved = folder.copy_of_what_is_saved("running-as-saved");
    assert_eq!(saved.read_what_is_saved(AGENTS_TO_END), "1\n");

    cx.executor().advance_clock(ALMOST_RESTING);
    assert!(is_running(&agent));
    cx.executor().advance_clock(RESTS_AFTER - ALMOST_RESTING);
    wait_until("the idle agent kept running", || !is_running(&agent));
    assert_eq!(shown(window, cx), GREETED);
    let saved = folder.copy_of_what_is_saved("resting-as-saved");
    assert_eq!(saved.read_what_is_saved(AGENTS_TO_END), "0\n");

    send("Repeat what I said", window, cx);
    let repeated = ["Repeat what I said", "Say hello."];
    wait_until_shown(&[&GREETED[..], &repeated].concat(), window, cx).await;
}

#[gpui_kit::test]
async fn what_was_cleared_stays_cleared_after_a_rest(cx: &mut TestAppContext) {
    let folder = Folder::new("cleared");
    let window = start(&folder, cx);
    open_folder(window, &folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&GREETED, window, cx).await;
    send("/clear", window, cx);
    let cleared = [
        "/clear",
        "Cleared",
        "Claude doesn't remember anything above this line",
    ];
    wait_until_shown(&[&GREETED[..], &cleared].concat(), window, cx).await;
    rest(&folder, cx);

    send("Repeat what I said", window, cx);
    let repeated = ["Repeat what I said", "Nothing."];
    let expected = [&GREETED[..], &cleared, &repeated].concat();
    wait_until_shown(&expected, window, cx).await;
}

#[gpui_kit::test]
async fn a_message_puts_off_the_rest(cx: &mut TestAppContext) {
    let folder = Folder::new("not-resting");
    let window = start(&folder, cx);
    open_folder(window, &folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&GREETED, window, cx).await;
    let agent = agent(&folder);
    cx.executor().advance_clock(ALMOST_RESTING);
    send("Take a while", window, cx);
    cx.executor().advance_clock(HOUR);
    assert!(is_running(&agent));

    fs::write(folder.path().join("start-answering"), "").expect("the folder is writable");
    let answered = [&GREETED[..], &["Take a while", "Hello."]].concat();
    wait_until_shown(&answered, window, cx).await;
}

#[gpui_kit::test]
async fn an_agent_in_a_turn_is_left_running(cx: &mut TestAppContext) {
    let writing = ["Start writing", "Once upon", "Working"];
    assert_left_running("Start writing", &writing, cx).await;
}

#[gpui_kit::test]
async fn an_agent_waiting_for_an_answer_is_left_running(cx: &mut TestAppContext) {
    assert_left_running("Ask to run make", &ASKING, cx).await;
}

#[gpui_kit::test]
async fn an_agent_rests_only_once_its_background_work_is_done(cx: &mut TestAppContext) {
    let watching = ["Watch for changes", "Watching."];
    let folder = assert_left_running("Watch for changes", &watching, cx).await;

    fs::write(folder.path().join("finish-watching"), "").expect("the folder is writable");
    let agent = agent(&folder);
    wait_until("the idle agent kept running", || {
        cx.run_until_parked();
        cx.executor().advance_clock(RESTS_AFTER);
        !is_running(&agent)
    });
}

#[gpui_kit::test]
async fn what_was_allowed_for_the_session_is_still_allowed_after_a_rest(cx: &mut TestAppContext) {
    let folder = Folder::new("allowed");
    let window = start(&folder, cx);
    open_folder(window, &folder, cx);
    send("Ask to run make", window, cx);
    wait_until_shown(&ASKING, window, cx).await;
    click_text("Allow for this session", window, cx);
    let done = ["Ask to run make", "Ran", "make"];
    wait_until_shown(&done, window, cx).await;
    rest(&folder, cx);

    send("Say hello", window, cx);
    wait_until_shown(&[&done[..], &GREETED].concat(), window, cx).await;
    let settings = fs::read_to_string(folder.path().join("settings")).expect("the agent started");
    assert_eq!(
        settings,
        r#"{"permissions":{"allow":["Bash(make *)"],"additionalDirectories":["/elsewhere"]}}"#
    );
}

async fn assert_left_running(request: &str, expected: &[&str], cx: &mut TestAppContext) -> Folder {
    let folder = Folder::new(&request.replace(' ', "-"));
    let window = start(&folder, cx);
    open_folder(window, &folder, cx);
    send(request, window, cx);
    wait_until_shown(expected, window, cx).await;
    cx.executor().advance_clock(HOUR);
    assert!(is_running(&agent(&folder)));
    folder
}

fn rest(folder: &Folder, cx: &mut TestAppContext) {
    let agent = agent(folder);
    cx.executor().advance_clock(RESTS_AFTER);
    wait_until("the idle agent kept running", || !is_running(&agent));
}

fn agent(folder: &Folder) -> String {
    fs::read_to_string(folder.path().join("process-id")).expect("the agent started")
}
