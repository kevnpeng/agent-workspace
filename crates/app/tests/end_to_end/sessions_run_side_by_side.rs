use crate::driver::{
    Folder, RESTS_AFTER, click, click_session, click_text, frames_drawn, is_running, open_project,
    press, press_at_once, quit, send, sessions_shown, shown, start, type_message, unsent_message,
    wait_for_sessions, wait_until, wait_until_shown,
};
use gpui_kit::{AnyWindowHandle, TestAppContext, VisualTestContext};
use std::fs;

#[gpui_kit::test]
async fn a_session_keeps_going_while_another_is_open(cx: &mut TestAppContext) {
    let folder = Folder::new("side-by-side");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    assert_eq!(sessions_shown(window, cx), ["Sessions"]);
    send("Start writing", window, cx);
    wait_until_shown(&["Start writing", "Once upon", "Working"], window, cx).await;

    click("new-session", window, cx);
    assert!(shown(window, cx).is_empty());
    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;
    wait_for_story("working", window, cx);

    fs::write(folder.path().join("finish-writing"), "").expect("the folder is writable");
    wait_for_story("review", window, cx);
    assert_eq!(shown(window, cx), ["Say hello", "Hello."]);

    click_session("Start writing", window, cx);
    wait_until_shown(&["Start writing", "Once upon a time."], window, cx).await;
    wait_for_story("now", window, cx);
}

#[gpui_kit::test]
fn writing_in_another_session_draws_nothing(cx: &mut TestAppContext) {
    let folder = Folder::new("quiet-writing");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let request = "Write 5000 words when told";
    send(request, window, cx);
    press("cmd-n", window, cx);
    let listed = |status| ["Sessions", "project", request, status];
    wait_for_sessions(&listed("working"), window, cx);
    let drawn_before = frames_drawn(window, cx);
    fs::write(folder.path().join("told"), "").expect("the folder is writable");
    wait_for_sessions(&listed("review"), window, cx);
    let drawn = frames_drawn(window, cx) - drawn_before;
    assert_eq!(drawn, 1, "only the new status needs a frame");
}

#[gpui_kit::test]
async fn every_idle_agent_is_stopped_whether_or_not_it_is_open(cx: &mut TestAppContext) {
    let folder = Folder::new("all-idle");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let mut agents = Vec::new();
    for request in ["Say hello first", "Say hello second"] {
        press("cmd-n", window, cx);
        send(request, window, cx);
        wait_until_shown(&[request, "Hello."], window, cx).await;
        agents.push(folder.last_agent());
    }
    assert_ne!(agents[0], agents[1]);
    assert!(agents.iter().all(|agent| is_running(agent)));

    cx.executor().advance_clock(RESTS_AFTER);
    wait_until("an idle agent kept running", || {
        !agents.iter().any(|agent| is_running(agent))
    });

    click_session("Say hello first", window, cx);
    wait_until_shown(&["Say hello first", "Hello."], window, cx).await;
    send("Repeat what I said", window, cx);
    let expected = [
        "Say hello first",
        "Hello.",
        "Repeat what I said",
        "Say hello first.",
    ];
    wait_until_shown(&expected, window, cx).await;
}

#[gpui_kit::test]
async fn what_a_session_allowed_lasts_while_another_is_open(cx: &mut TestAppContext) {
    let folder = Folder::new("allowed-elsewhere");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask to run make", window, cx);
    wait_for_sessions(
        &["Sessions", "project", "Ask to run make", "approve"],
        window,
        cx,
    );
    click_text("Allow for this session", window, cx);
    let done = ["Ask to run make", "Ran", "make"];
    wait_until_shown(&done, window, cx).await;
    let resting = folder.last_agent();
    press("cmd-n", window, cx);
    cx.executor().advance_clock(RESTS_AFTER);
    wait_until("the idle agent kept running", || !is_running(&resting));
    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;

    click_session("Ask to run make", window, cx);
    send("Say hello", window, cx);
    wait_until_shown(&[&done[..], &["Say hello", "Hello."]].concat(), window, cx).await;
    let settings = fs::read_to_string(folder.path().join("settings")).expect("the agent started");
    assert!(settings.contains("Bash(make *)"), "{settings}");
}

#[gpui_kit::test]
async fn an_unsent_message_waits_for_its_session(cx: &mut TestAppContext) {
    let folder = Folder::new("drafts");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;
    cx.executor().advance_clock(RESTS_AFTER);
    type_message("For the first", window, cx);
    press("cmd-n", window, cx);
    assert_eq!(unsent_message(window, cx), "");
    type_message("For the new one", window, cx);

    press("ctrl-tab", window, cx);
    assert_eq!(shown(window, cx), ["Say hello", "Hello."]);
    assert_eq!(unsent_message(window, cx), "For the first");
    press("cmd-n", window, cx);
    assert_eq!(unsent_message(window, cx), "For the new one");
}

#[gpui_kit::test]
async fn the_keyboard_moves_between_sessions(cx: &mut TestAppContext) {
    let folder = Folder::new("keyboard");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let requests = ["Say hello 1", "Say hello 2", "Say hello 3"];
    for request in requests {
        press("cmd-n", window, cx);
        send(request, window, cx);
        wait_until_shown(&[request, "Hello."], window, cx).await;
    }
    for (key, expected) in [
        ("ctrl-tab", requests[1]),
        ("ctrl-tab", requests[0]),
        ("ctrl-tab", requests[2]),
        ("ctrl-shift-tab", requests[0]),
    ] {
        press(key, window, cx);
        assert_eq!(shown(window, cx), [expected, "Hello."]);
    }
}

#[gpui_kit::test]
async fn a_session_that_loads_late_does_not_replace_a_new_one(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("loads-late");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    for request in ["Say hello 1", "Say hello 2"] {
        press("cmd-n", window, before);
        send(request, window, before);
        wait_until_shown(&[request, "Hello."], window, before).await;
    }
    quit(before);

    let window = start(&folder, after);
    press_at_once(&["ctrl-tab", "cmd-n"], window, after);
    assert!(shown(window, after).is_empty());
    press("ctrl-shift-tab", window, after);
    assert_eq!(shown(window, after), ["Say hello 2", "Hello."]);
}

#[gpui_kit::test]
async fn pressing_twice_quickly_moves_two_sessions(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("pressed-twice");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    for request in ["Say hello 1", "Say hello 2", "Say hello 3"] {
        press("cmd-n", window, before);
        send(request, window, before);
        wait_until_shown(&[request, "Hello."], window, before).await;
    }
    quit(before);

    let window = start(&folder, after);
    press_at_once(&["ctrl-tab", "ctrl-tab"], window, after);
    assert_eq!(shown(window, after), ["Say hello 1", "Hello."]);
    press_at_once(&["ctrl-shift-tab", "ctrl-shift-tab"], window, after);
    assert_eq!(shown(window, after), ["Say hello 3", "Hello."]);
}

#[gpui_kit::test]
fn coming_back_to_the_window_brings_the_times_up_to_date(cx: &mut TestAppContext) {
    let folder = Folder::new("coming-back");
    let window = start(&folder, cx);
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.deactivate_window();
    let drawn_before = frames_drawn(window, cx);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    assert!(frames_drawn(window, cx) > drawn_before);
}

fn wait_for_story(status: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let expected = [
        "Sessions",
        "project",
        "Say hello",
        "now",
        "Start writing",
        status,
    ];
    wait_for_sessions(&expected, window, cx);
}
