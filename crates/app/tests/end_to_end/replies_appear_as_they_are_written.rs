use crate::driver::{
    Folder, frames_drawn, open_project, send, shown, start, wait_until, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::fs;

const ONE_WAITING_UPDATE_AND_ONE_WITH_THE_REST: u64 = 2;
const ON_ARRIVAL_AND_ONCE_FORMATTED: u64 = 2;

#[gpui_kit::test]
async fn a_reply_shows_before_it_is_finished(cx: &mut TestAppContext) {
    let folder = Folder::new("writing");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Start writing", window, cx);
    wait_until_shown(&["Start writing", "Once upon", "Working"], window, cx).await;

    fs::write(folder.path().join("finish-writing"), "").expect("the folder is writable");
    wait_until_shown(&["Start writing", "Once upon a time."], window, cx).await;
}

#[gpui_kit::test]
async fn text_that_arrives_between_two_frames_is_drawn_together(cx: &mut TestAppContext) {
    let folder = Folder::new("burst");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Write 10000 words", window, cx);
    let answered = folder.path().join("answered");
    wait_until("the agent never finished", || answered.exists());
    let drawn_before = frames_drawn(window, cx);
    wait_until("the turn never ended", || {
        cx.run_until_parked();
        !shown(window, cx).contains(&"Working".into())
    });
    let drawn = frames_drawn(window, cx) - drawn_before;

    assert!(
        drawn <= ONE_WAITING_UPDATE_AND_ONE_WITH_THE_REST * ON_ARRIVAL_AND_ONCE_FORMATTED,
        "10,000 pieces of text drew {drawn} frames while the app was busy"
    );
}
