use crate::driver::{self, Folder, open_project, send, start, wait_until_shown};
use gpui_kit::{TestAppContext, VisualContext, VisualTestContext};
use std::time::Duration;

const HOUR: Duration = Duration::from_secs(60 * 60);

#[gpui_kit::test]
fn an_idle_app_draws_no_frames(cx: &mut TestAppContext) {
    let folder = Folder::new("nothing-open");
    let window = start(&folder, cx);
    assert_idle(&mut VisualTestContext::from_window(window, cx));
}

#[gpui_kit::test]
async fn an_idle_conversation_draws_no_frames(cx: &mut TestAppContext) {
    let folder = Folder::new("idle");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    assert_idle(&mut VisualTestContext::from_window(window, cx));

    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;
    assert_idle(&mut VisualTestContext::from_window(window, cx));
}

#[gpui_kit::test]
async fn a_turn_draws_no_frames_until_something_arrives(cx: &mut TestAppContext) {
    let folder = Folder::new("waiting");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Keep working", window, cx);
    wait_until_shown(&["Keep working", "Working on it.", "Working"], window, cx).await;
    assert_idle(&mut VisualTestContext::from_window(window, cx));
}

#[gpui_kit::test]
async fn an_approval_draws_no_frames_while_it_waits(cx: &mut TestAppContext) {
    let folder = Folder::new("idle-approval");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask about 1000 folders", window, cx);
    let command = format!("deploy{}", " folder".repeat(1_000));
    let scope = format!(
        "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with {command}."
    );
    let asking = [
        &["Ask about 1000 folders", "Run", &command, "waiting"][..],
        &[
            "Run this command?",
            "Deny",
            "Allow for this session",
            "Allow once",
        ],
        &[&command, &scope],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;
    assert_idle(&mut VisualTestContext::from_window(window, cx));
}

fn assert_idle(cx: &mut VisualTestContext) {
    assert!(frames_drawn(cx) > 0, "the window never drew");
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    deliver_requested_frames(cx);
    assert_idle_for_an_hour(cx, "active");
    cx.deactivate_window();
    assert_idle_for_an_hour(cx, "inactive");
}

fn assert_idle_for_an_hour(cx: &mut VisualTestContext, window_state: &str) {
    let drawn_before = frames_drawn(cx);
    cx.executor().advance_clock(HOUR);
    let drawn = frames_drawn(cx) - drawn_before;
    let requested = cx.update(|window, cx| window.simulate_next_frame(cx));
    assert_eq!(drawn, 0, "the {window_state} window drew frames");
    assert_eq!(requested, 0, "the {window_state} window asked for a frame");
    assert!(
        !timers_are_waiting(cx),
        "a timer keeps running while the window is {window_state}"
    );
}

fn deliver_requested_frames(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

fn frames_drawn(cx: &mut VisualTestContext) -> u64 {
    driver::frames_drawn(cx.window_handle(), cx)
}

fn timers_are_waiting(cx: &VisualTestContext) -> bool {
    cx.executor()
        .dispatcher()
        .as_test()
        .expect("the test simulates time")
        .scheduler()
        .has_pending_tasks()
}
