use crate::driver::{
    Folder, open_project, press, send, start, type_message, unsent_message, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::fs;

#[gpui_kit::test]
async fn each_message_gets_its_own_reply(cx: &mut TestAppContext) {
    let folder = Folder::new("replies");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;
    let first_process = fs::read(folder.path().join("process-id"));
    send("Say hello again", window, cx);
    wait_until_shown(
        &["Say hello", "Hello.", "Say hello again", "Hello."],
        window,
        cx,
    )
    .await;

    let second_process = fs::read(folder.path().join("process-id"));
    assert_eq!(
        first_process.expect("the agent runs in the chosen folder"),
        second_process.expect("the agent runs in the chosen folder"),
        "a session should keep one process"
    );
}

#[gpui_kit::test]
async fn a_message_typed_during_a_turn_is_kept(cx: &mut TestAppContext) {
    let folder = Folder::new("kept");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Keep working", window, cx);
    let working = ["Keep working", "Working on it.", "Working"];
    wait_until_shown(&working, window, cx).await;

    type_message("Say hello", window, cx);
    press("enter", window, cx);

    wait_until_shown(&working, window, cx).await;
    assert_eq!(unsent_message(window, cx), "Say hello");
}

#[gpui_kit::test]
async fn a_blank_message_is_not_sent(cx: &mut TestAppContext) {
    let folder = Folder::new("blank");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    press("enter", window, cx);
    send("  ", window, cx);

    assert!(!folder.path().join("process-id").exists());
    wait_until_shown(&[], window, cx).await;
}

#[gpui_kit::test]
async fn work_that_finishes_later_is_added_to_the_conversation(cx: &mut TestAppContext) {
    let folder = Folder::new("later");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Build in the background", window, cx);
    let building = [
        "Build in the background",
        "Running",
        "make",
        "The build is running.",
    ];
    wait_until_shown(&building, window, cx).await;

    fs::write(folder.path().join("finish-building"), "").expect("the folder is writable");
    let built = [
        "Build in the background",
        "Ran",
        "make",
        "failed",
        "The build is running.",
        "The build failed.",
    ];
    wait_until_shown(&[&built[..], &["Working"]].concat(), window, cx).await;

    fs::write(folder.path().join("finish-following-up"), "").expect("the folder is writable");
    wait_until_shown(&built, window, cx).await;

    send("Say hello", window, cx);
    wait_until_shown(&[&built[..], &["Say hello", "Hello."]].concat(), window, cx).await;
}
