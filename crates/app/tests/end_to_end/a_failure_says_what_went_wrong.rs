use crate::driver::{
    Folder, click, open_folder, send, start, start_with, wait_until, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::fs;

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
    let reason = "Claude Code stopped unexpectedly (exit status: 1). Its last warning or error was: Out of memory";
    wait_until_shown(&["Crash", reason, "New session"], window, cx).await;

    click("new-session", window, cx);
    wait_until_shown(&[], window, cx).await;
    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;
}

#[gpui_kit::test]
async fn the_last_replies_show_before_the_agent_exits(cx: &mut TestAppContext) {
    let folder = Folder::new("exiting");
    let window = start(cx);
    open_folder(window, &folder, cx);

    send("Stop answering", window, cx);
    let silent = folder.path().join("silent");
    wait_until("the agent never closed its output", || silent.exists());
    let replies: Vec<_> = (1..=20).map(|number| format!("Reply {number}.")).collect();
    let answered: Vec<_> = ["Stop answering"]
        .into_iter()
        .chain(replies.iter().map(String::as_str))
        .collect();
    wait_until_shown(&[&answered[..], &["Working"]].concat(), window, cx).await;

    fs::write(folder.path().join("finish-exiting"), "").expect("the folder is writable");
    let reason = "Claude Code stopped unexpectedly (exit status: 1).";
    wait_until_shown(
        &[&answered[..], &[reason, "New session"]].concat(),
        window,
        cx,
    )
    .await;
}

#[gpui_kit::test]
async fn an_old_warning_is_not_blamed_for_a_kill(cx: &mut TestAppContext) {
    let folder = Folder::new("killed");
    let window = start(cx);
    open_folder(window, &folder, cx);

    send("Get killed", window, cx);
    let reason = "Claude Code stopped unexpectedly (signal: 9 (SIGKILL)). Its last warning or error was: Ignoring 1 permissions.allow entry from .claude/settings.json";
    wait_until_shown(&["Get killed", reason, "New session"], window, cx).await;
}

#[gpui_kit::test]
async fn a_message_a_hook_blocks_says_why(cx: &mut TestAppContext) {
    let folder = Folder::new("blocked");
    let window = start(cx);
    open_folder(window, &folder, cx);

    send("Skip the ticket", window, cx);
    let blocked = [
        "Skip the ticket",
        "Failed",
        "UserPromptSubmit operation blocked by hook:\nTickets only please",
    ];
    wait_until_shown(&blocked, window, cx).await;

    send("Say hello", window, cx);
    wait_until_shown(
        &[&blocked[..], &["Say hello", "Hello."]].concat(),
        window,
        cx,
    )
    .await;
}

#[gpui_kit::test]
async fn a_missing_agent_says_how_to_get_it(cx: &mut TestAppContext) {
    let folder = Folder::new("missing");
    let window = start_with(folder.path().join("not-installed"), None, cx);
    open_folder(window, &folder, cx);

    send("Say hello", window, cx);
    let advice = "Marimba couldn't find Claude Code. Install it, and check that `claude` runs in a terminal.";
    wait_until_shown(&["Say hello", advice, "New session"], window, cx).await;
}

#[gpui_kit::test]
async fn a_folder_that_was_deleted_is_named(cx: &mut TestAppContext) {
    let folder = Folder::new("deleted");
    let window = start(cx);
    open_folder(window, &folder, cx);
    fs::remove_dir(folder.path()).expect("the folder is empty");

    send("Say hello", window, cx);
    let reason = format!(
        "The folder {} isn't there any more.",
        folder.path().display()
    );
    wait_until_shown(&["Say hello", &reason, "New session"], window, cx).await;
}
