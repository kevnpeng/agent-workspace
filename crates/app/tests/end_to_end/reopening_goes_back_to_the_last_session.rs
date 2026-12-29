use crate::driver::{
    Folder, open_project, quit, scroll, send, shown, start, unsent_message, wait_until,
    wait_until_shown,
};
use gpui_kit::{AnyWindowHandle, Pixels, TestAppContext, px};
use std::fs;

const PROJECT_SCREEN: [&str; 1] = ["Open project…"];
const CUT_OFF: &str = "Marimba closed while Claude was still working. Claude may have kept changing files until you reopened Marimba, so check them before you go on.";
const STEP: Pixels = px(300.);

#[gpui_kit::test]
async fn a_session_goes_on_after_reopening(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("reopened");
    let window = start(&folder, before);
    assert_eq!(shown(window, before), PROJECT_SCREEN);
    open_project(window, &folder, before);
    send("Use tools", window, before);
    fs::write(folder.path().join("finish-tools"), "").expect("the folder is writable");
    wait_for_the_end_of("Ran", window, before);
    send("Say hello", window, before);
    wait_for_the_end_of("Hello.", window, before);
    let conversation = shown(window, before);
    quit(before);

    let window = start(&folder, after);
    assert_eq!(shown(window, after), conversation);
    send("Repeat what I said", window, after);
    let repeated = ["Repeat what I said", "Use tools. Say hello."];
    let expected: Vec<_> = conversation
        .iter()
        .map(|text| &**text)
        .chain(repeated)
        .collect();
    wait_until_shown(&expected, window, after).await;
}

#[gpui_kit::test]
async fn results_that_never_came_are_still_unknown(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unknown");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Send nothing readable", window, before);
    fs::write(folder.path().join("finish-the-turn"), "").expect("the folder is writable");
    wait_for_the_end_of("All 40 tests pass.", window, before);
    let conversation = shown(window, before);
    assert!(conversation.contains(&"result unknown".into()));
    assert!(conversation.contains(&"2 unknown".into()));
    quit(before);

    let window = start(&folder, after);
    assert_eq!(shown(window, after), conversation);
}

#[gpui_kit::test]
async fn a_turn_cut_off_by_quitting_says_it_was_stopped(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("cut-off");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Start writing", window, before);
    let writing = ["Start writing", "Once upon", "Working"];
    wait_until_shown(&writing, window, before).await;
    quit(before);

    let window = start(&folder, after);
    let stopped = ["Start writing", "Once upon", "Stopped"];
    assert_eq!(shown(window, after), stopped);
}

#[gpui_kit::test]
async fn a_turn_cut_off_by_a_crash_does_not_claim_the_agent_stopped(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("still-running");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Ask to run make", window, before);
    wait_until("the agent never asked", || {
        before.run_until_parked();
        shown(window, before).contains(&"Allow once".into())
    });
    let as_the_crash_left_it = folder.copy_of_what_is_saved("after-the-crash");

    let window = start(&as_the_crash_left_it, after);
    assert_eq!(
        shown(window, after),
        [
            "Ask to run make",
            "Run",
            "make",
            "result unknown",
            "Cut off",
            CUT_OFF,
        ]
    );
}

#[gpui_kit::test]
fn a_request_that_never_reached_an_agent_can_still_be_sent(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("never-sent");
    folder.git(&["update-ref", "-d", "HEAD"]);
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Say hello", window, before);
    wait_until("it never failed", || {
        before.run_until_parked();
        unsent_message(window, before) == "Say hello"
    });
    quit(before);

    let window = start(&folder, after);
    assert_eq!(shown(window, after)[..2], ["Say hello", "Failed"]);
    assert_eq!(unsent_message(window, after), "Say hello");
}

#[gpui_kit::test]
async fn background_work_cut_off_by_a_crash_says_so(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("background");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Build in the background", window, before);
    wait_for_the_end_of("The build is running.", window, before);
    let as_the_crash_left_it = folder.copy_of_what_is_saved("background-after-the-crash");

    let window = start(&as_the_crash_left_it, after);
    assert_eq!(
        shown(window, after),
        [
            "Build in the background",
            "Run",
            "make",
            "result unknown",
            "The build is running.",
            "Cut off",
            CUT_OFF,
        ]
    );
}

#[gpui_kit::test]
fn a_long_session_loads_as_it_is_scrolled(before: &mut TestAppContext, after: &mut TestAppContext) {
    let folder = Folder::new("long-reopened");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Reply 1000 times", window, before);
    wait_for_the_end_of("Reply 1000.", window, before);
    assert_every_reply_is_there(window, before);
    quit(before);

    let window = start(&folder, after);
    assert_eq!(shown(window, after).last(), Some(&"Reply 1000.".into()));
    assert_every_reply_is_there(window, after);
}

#[gpui_kit::test]
fn a_second_app_says_the_first_is_using_the_sessions(
    first: &mut TestAppContext,
    second: &mut TestAppContext,
) {
    let folder = Folder::new("twice");
    start(&folder, first);
    let window = start(&folder, second);
    let problem = [
        "Marimba is already open",
        "Another copy is using your sessions. Use that one, or quit both and open Marimba again.",
    ];
    assert_eq!(shown(window, second), problem);
}

#[gpui_kit::test]
fn sessions_from_another_version_say_what_to_do(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("another-version");
    start(&folder, before);
    quit(before);
    folder.change_what_is_saved("PRAGMA user_version = 999");

    let window = start(&folder, after);
    let file = folder.sessions().display().to_string();
    let problem = [
        "A different version of Marimba saved your sessions",
        "Open them with that version, or move the file elsewhere to start fresh.",
        &file,
        "Show file in Finder",
    ];
    assert_eq!(shown(window, after), problem);
}

fn wait_for_the_end_of(answer: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until("the turn never ended", || {
        cx.run_until_parked();
        let shown = shown(window, cx);
        let is_going = ["Working", "waiting"].map(|state| shown.contains(&state.into()));
        shown.contains(&answer.into()) && is_going == [false, false]
    });
}

fn assert_every_reply_is_there(window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut lowest = replies(&shown(window, cx))[0];
    while lowest > 1 {
        scroll(STEP, window, cx);
        let numbers = replies(&shown(window, cx));
        let (first, last) = (numbers[0], numbers[numbers.len() - 1]);
        assert!(numbers.is_sorted_by(|a, b| b - a == 1), "{numbers:?}");
        assert!(
            first < lowest && last + 1 >= lowest,
            "{lowest} to {numbers:?}"
        );
        lowest = first;
    }
    scroll(STEP, window, cx);
    assert_eq!(shown(window, cx)[0], "Reply 1000 times");
}

fn replies(shown: &[String]) -> Vec<usize> {
    let number = |text: &String| text.strip_prefix("Reply ")?.strip_suffix('.')?.parse().ok();
    shown.iter().filter_map(number).collect()
}
