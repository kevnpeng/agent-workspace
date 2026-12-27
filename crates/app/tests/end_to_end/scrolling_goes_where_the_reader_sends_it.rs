use crate::driver::{
    Folder, can_send, on_screen, open_folder, press, scroll, send, shown, start, type_message,
    wait_until,
};
use gpui_kit::{AnyWindowHandle, Pixels, TestAppContext, px};
use std::fs;

const A_FEW: usize = 30;
const TOO_MANY_TO_KEEP_FORMATTED: usize = 250;
const STEP: Pixels = px(300.);
const MORE_THAN_A_STEP_FROM_THE_TOP: &str = "Paragraph 6.";

#[gpui_kit::test]
fn a_long_reply_can_be_scrolled_back_through(cx: &mut TestAppContext) {
    scroll_back_to_a_long_reply(A_FEW, cx);
}

#[gpui_kit::test]
fn a_long_reply_from_long_ago_can_be_scrolled_back_through(cx: &mut TestAppContext) {
    scroll_back_to_a_long_reply(TOO_MANY_TO_KEEP_FORMATTED, cx);
}

#[gpui_kit::test]
fn new_text_does_not_move_someone_who_scrolled_up(cx: &mut TestAppContext) {
    let folder = Folder::new("scrolled");
    let window = start(cx);
    open_folder(window, &folder, cx);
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

fn scroll_back_to_a_long_reply(replies_since: usize, cx: &mut TestAppContext) {
    let folder = Folder::new(&format!("scrolled-back-{replies_since}"));
    let window = start(cx);
    open_folder(window, &folder, cx);
    ask("Write 300 paragraphs", "Paragraph 300.", window, cx);
    let last = format!("Reply {replies_since}.");
    ask(&format!("Reply {replies_since} times"), &last, window, cx);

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
