use crate::driver::{
    Folder, open_project, press, send, shown, start, start_with, type_message, unsent_message,
    wait_until, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::{fs, process::Command};

const CRASHED: [&str; 3] = [
    "Crash",
    "Failed",
    "Claude Code stopped unexpectedly (exit status: 1). It last said: Out of memory\nSend another message to carry on.",
];

#[gpui_kit::test]
async fn a_failed_turn_can_be_followed_by_another(cx: &mut TestAppContext) {
    let folder = Folder::new("failed");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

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
async fn a_session_carries_on_after_a_crash(cx: &mut TestAppContext) {
    let folder = Folder::new("crashed");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Crash", window, cx);
    wait_until_shown(&CRASHED, window, cx).await;
    assert_eq!(unsent_message(window, cx), "");

    send("Repeat what I said", window, cx);
    let answered = ["Repeat what I said", "Crash."];
    wait_until_shown(&[&CRASHED[..], &answered].concat(), window, cx).await;
}

#[gpui_kit::test]
async fn a_session_the_agent_lost_goes_on_without_its_memory(cx: &mut TestAppContext) {
    let folder = Folder::new("lost");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Crash", window, cx);
    wait_until_shown(&CRASHED, window, cx).await;
    let agent = folder.last_agent();
    fs::remove_file(folder.path().join(format!("claude-{agent}"))).expect("it kept the session");

    send("Repeat what I said", window, cx);
    let lost = [
        "Repeat what I said",
        "Failed",
        "Claude Code no longer has this conversation. Send the message again to go on, but Claude won't remember anything above it.",
    ];
    wait_until_shown(&[&CRASHED[..], &lost].concat(), window, cx).await;
    assert_eq!(unsent_message(window, cx), "Repeat what I said");

    press("enter", window, cx);
    let answered = ["Repeat what I said", "Nothing."];
    let expected = [&CRASHED[..], &lost, &answered].concat();
    wait_until_shown(&expected, window, cx).await;
}

#[gpui_kit::test]
fn a_message_that_comes_back_does_not_replace_a_newer_one(cx: &mut TestAppContext) {
    let folder = Folder::new("came-back");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Take a while", window, cx);
    type_message("Say hello", window, cx);
    let process_id = folder.path().join("process-id");
    wait_until("the agent never started", || {
        fs::read_to_string(&process_id).is_ok_and(|id| !id.is_empty())
    });
    let agent = fs::read_to_string(process_id).expect("the agent started");
    Command::new("kill")
        .args(["-KILL", &agent])
        .status()
        .expect("kill runs");
    wait_until("the failure never showed", || {
        cx.run_until_parked();
        shown(window, cx).contains(&"Failed".into())
    });
    assert_eq!(unsent_message(window, cx), "Say hello");
}

#[gpui_kit::test]
async fn the_last_replies_show_before_the_agent_exits(cx: &mut TestAppContext) {
    let folder = Folder::new("exiting");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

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
    let reason =
        "Claude Code stopped unexpectedly (exit status: 1). Send another message to carry on.";
    wait_until_shown(&[&answered[..], &["Failed", reason]].concat(), window, cx).await;
}

#[gpui_kit::test]
async fn an_old_warning_is_not_blamed_for_a_kill(cx: &mut TestAppContext) {
    let folder = Folder::new("killed");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Get killed", window, cx);
    let reason = "Claude Code stopped unexpectedly (signal: 9 (SIGKILL)). It last said: Ignoring 1 permissions.allow entry from .claude/settings.json\nSend another message to carry on.";
    wait_until_shown(&["Get killed", "Failed", reason], window, cx).await;
}

#[gpui_kit::test]
async fn a_message_a_hook_blocks_says_why(cx: &mut TestAppContext) {
    let folder = Folder::new("blocked");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Skip the ticket", window, cx);
    let blocked = [
        "Skip the ticket",
        "Blocked",
        "A hook stopped this: Tickets only please",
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
    let window = start_with(folder.path().join("not-installed"), None, &folder, cx);
    open_project(window, &folder, cx);

    send("Say hello", window, cx);
    let advice = "Marimba couldn't find Claude Code. Install it, and check that `claude` runs in a terminal.";
    wait_until_shown(&["Say hello", "Failed", advice], window, cx).await;
    assert_eq!(unsent_message(window, cx), "Say hello");
}

#[gpui_kit::test]
async fn a_project_that_was_deleted_is_named(cx: &mut TestAppContext) {
    let folder = Folder::new("deleted");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    fs::remove_dir_all(folder.path()).expect("the project is ours");

    send("Say hello", window, cx);
    let reason = format!(
        "Marimba couldn't set up a worktree for this session. The folder {} isn't there any more.",
        folder.path().display()
    );
    wait_until_shown(&["Say hello", "Failed", &reason], window, cx).await;
    assert_eq!(unsent_message(window, cx), "Say hello");
}
