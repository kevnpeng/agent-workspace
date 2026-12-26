use crate::driver::{Folder, click, open_folder, send, start, start_with, wait_until_shown};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn a_failed_turn_can_be_followed_by_another(cx: &mut TestAppContext) {
    let folder = Folder::new("failed");
    let window = start(cx);
    open_folder(window, &folder, cx);

    send("Fail", window, cx);
    let failed = ["Fail", "Failed", "The model is busy."];
    wait_until_shown(&failed, window, cx).await;

    send("Say hello", window, cx);
    wait_until_shown(
        &[&failed[..], &["Say hello", "Hello."]].concat(),
        window,
        cx,
    )
    .await;
}

#[gpui_kit::test]
async fn a_crash_ends_the_session_and_offers_a_new_one(cx: &mut TestAppContext) {
    let folder = Folder::new("crashed");
    let window = start(cx);
    open_folder(window, &folder, cx);

    send("Crash", window, cx);
    wait_until_shown(&["Crash", "Claude Code stopped: Out of memory"], window, cx).await;

    click("new-session", window, cx);
    wait_until_shown(&[], window, cx).await;
    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;
}

#[gpui_kit::test]
async fn a_missing_agent_says_how_to_get_it(cx: &mut TestAppContext) {
    let folder = Folder::new("missing");
    let window = start_with(folder.path().join("not-installed"), cx);
    open_folder(window, &folder, cx);

    send("Say hello", window, cx);
    let advice = "Marimba couldn't find Claude Code. Install it, and check that `claude` runs in a terminal.";
    wait_until_shown(&["Say hello", advice], window, cx).await;
}

#[gpui_kit::test]
async fn a_folder_that_was_deleted_is_named(cx: &mut TestAppContext) {
    let folder = Folder::new("deleted");
    let window = start(cx);
    open_folder(window, &folder, cx);
    std::fs::remove_dir(folder.path()).expect("the folder is empty");

    send("Say hello", window, cx);
    let reason = format!(
        "The folder {} isn't there any more.",
        folder.path().display()
    );
    wait_until_shown(&["Say hello", &reason], window, cx).await;
}
