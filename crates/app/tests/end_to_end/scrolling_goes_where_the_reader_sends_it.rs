use crate::driver::{
    Folder, can_send, on_screen, open_project, press, quit, scroll, send, shown, start,
    type_message, wait_until,
};
use gpui_kit::{AnyWindowHandle, Pixels, TestAppContext, px};
use std::fs;

const A_FEW: usize = 30;
const TOO_MANY_TO_KEEP_FORMATTED: usize = 250;
const ALMOST_TOO_MANY_TO_KEEP: usize = 396;
const STEP: Pixels = px(300.);
const MORE_THAN_A_STEP_FROM_THE_TOP: &str = "Paragraph 6.";

#[gpui_kit::test]
fn a_long_reply_can_be_scrolled_back_through(cx: &mut TestAppContext) {
    let folder = Folder::new("scrolled-back");
    let window = ask_for_a_long_reply(&folder, A_FEW, cx);
    scroll_back_to_the_long_reply(window, cx);
}

#[gpui_kit::test]
fn a_long_reply_from_long_ago_can_be_scrolled_back_through(cx: &mut TestAppContext) {
    let folder = Folder::new("scrolled-far-back");
    let window = ask_for_a_long_reply(&folder, TOO_MANY_TO_KEEP_FORMATTED, cx);
    scroll_back_to_the_long_reply(window, cx);
}

#[gpui_kit::test]
fn a_reopened_session_can_be_scrolled_back_through(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("scrolled-back-later");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    ask("Reply 250 times", "Reply 250.", window, before);
    ask("Write 300 paragraphs", "Paragraph 300.", window, before);
    ask("Reply 30 times", "Reply 30.", window, before);
    quit(before);

    let window = start(&folder, after);
    scroll_back_to_the_long_reply(window, after);
}

#[gpui_kit::test]
fn new_text_does_not_take_away_what_someone_is_reading(cx: &mut TestAppContext) {
    let folder = Folder::new("reading");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    ask(
        &format!("Reply {ALMOST_TOO_MANY_TO_KEEP} times"),
        &format!("Reply {ALMOST_TOO_MANY_TO_KEEP}."),
        window,
        cx,
    );
    ask(
        "Build in the background",
        "The build is running.",
        window,
        cx,
    );
    type_message("Say hello", window, cx);
    while !shown(window, cx).contains(&"Reply 1.".into()) {
        scroll(STEP, window, cx);
    }
    let reading = on_screen(window, cx);

    fs::write(folder.path().join("finish-building"), "").expect("the folder is writable");
    wait_until("the agent never followed up", || !can_send(window, cx));
    fs::write(folder.path().join("finish-following-up"), "").expect("the folder is writable");
    wait_until("the follow-up never ended", || can_send(window, cx));
    assert_eq!(on_screen(window, cx), reading);
}

#[gpui_kit::test]
fn new_text_does_not_move_someone_who_scrolled_up(cx: &mut TestAppContext) {
    let folder = Folder::new("scrolled");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    ask("Reply 100 times", "Reply 100.", window, cx);
    ask(
        "Build in the background",
        "The build is running.",
        window,
        cx,
    );
    type_message("Say hello", window, cx);
    scroll(px(1_000.), window, cx);
    let reading = on_screen(window, cx);
    assert!(!shown(window, cx).contains(&"The build is running.".into()));
    assert!(can_send(window, cx));

    fs::write(folder.path().join("finish-building"), "").expect("the folder is writable");
    wait_until("the agent never followed up", || !can_send(window, cx));
    fs::write(folder.path().join("finish-following-up"), "").expect("the folder is writable");
    wait_until("the follow-up never ended", || can_send(window, cx));
    assert_eq!(on_screen(window, cx), reading);

    press("enter", window, cx);
    wait_for("Hello.", window, cx);
    assert!(shown(window, cx).contains(&"The build failed.".into()));
}

fn ask_for_a_long_reply(
    folder: &Folder,
    replies_since: usize,
    cx: &mut TestAppContext,
) -> AnyWindowHandle {
    let window = start(folder, cx);
    open_project(window, folder, cx);
    ask("Write 300 paragraphs", "Paragraph 300.", window, cx);
    let last = format!("Reply {replies_since}.");
    ask(&format!("Reply {replies_since} times"), &last, window, cx);
    window
}

fn scroll_back_to_the_long_reply(window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut before = on_screen(window, cx);
    while !before
        .iter()
        .any(|(text, _)| text.starts_with(MORE_THAN_A_STEP_FROM_THE_TOP))
    {
        scroll(STEP, window, cx);
        let after = on_screen(window, cx);
        assert_eq!(
            distance_moved(&before, &after),
            Some(STEP),
            "from {before:#?} to {after:#?}"
        );
        before = after;
    }
}

fn distance_moved(before: &[(String, Pixels)], after: &[(String, Pixels)]) -> Option<Pixels> {
    before.iter().find_map(|(text, top_before)| {
        let (_, top_after) = after.iter().find(|(still_shown, _)| still_shown == text)?;
        Some(*top_after - *top_before)
    })
}

fn ask(request: &str, end_of_the_answer: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    send(request, window, cx);
    wait_for(end_of_the_answer, window, cx);
    wait_until("the turn never ended", || {
        cx.run_until_parked();
        !shown(window, cx).contains(&"Working".into())
    });
}

fn wait_for(start: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until("the text never appeared", || {
        cx.run_until_parked();
        shown(window, cx).iter().any(|text| text.starts_with(start))
    });
}
