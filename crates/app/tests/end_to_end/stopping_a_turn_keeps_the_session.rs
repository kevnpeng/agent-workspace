use crate::driver::{Folder, click, open_project, press, send, start, wait_until_shown};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn the_stop_button_and_escape_end_the_turn(cx: &mut TestAppContext) {
    let folder = Folder::new("stopping");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let mut conversation = Vec::new();
    for stop_with in ["the button", "escape"] {
        send("Work until stopped", window, cx);
        conversation.extend(["Work until stopped", "Once"]);
        wait_until_shown(&[&conversation[..], &["Working"]].concat(), window, cx).await;

        if stop_with == "escape" {
            press("escape", window, cx);
        } else {
            click("stop", window, cx);
        }
        conversation.push("Stopped");
        wait_until_shown(&conversation, window, cx).await;
    }

    press("escape", window, cx);
    send("Say hello", window, cx);
    conversation.extend(["Say hello", "Hello."]);
    wait_until_shown(&conversation, window, cx).await;
}

#[gpui_kit::test]
async fn stopping_withdraws_what_was_waiting(cx: &mut TestAppContext) {
    let folder = Folder::new("withdrawing");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Ask to run deploy", window, cx);
    let asking = [
        "Ask to run deploy",
        "Run",
        "deploy",
        "waiting",
        "Run\u{a0}",
        "deploy",
        "?",
        "Deny",
        "Allow for this session",
        "Allow once",
        "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with deploy.",
    ];
    wait_until_shown(&asking, window, cx).await;

    click("stop", window, cx);
    let stopped = ["Ask to run deploy", "Run", "deploy", "stopped", "Stopped"];
    wait_until_shown(&stopped, window, cx).await;

    send("Ask to read a.md", window, cx);
    let asking = [
        &stopped[..],
        &["Ask to read a.md", "Read", "a.md", "waiting"],
        &["Read\u{a0}", "a.md", "?", "Deny", "Allow once"],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;

    press("escape", window, cx);
    let stopped = [
        &stopped[..],
        &["Ask to read a.md", "Read", "a.md", "stopped", "Stopped"],
    ];
    wait_until_shown(&stopped.concat(), window, cx).await;
    assert!(!folder.path().join("answer-a").exists());
}
