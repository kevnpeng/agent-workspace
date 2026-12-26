use crate::driver::{
    Folder, is_running, open_folder, press, send, shown, start, start_in, type_message,
    unsent_message, wait_until_shown,
};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;

const GREETED: [&str; 2] = ["Say hello", "Hello."];
const REMEMBERS_NOTHING: [&str; 2] = ["Repeat what I said", "Nothing."];

#[gpui_kit::test]
async fn a_new_session_starts_empty_in_the_same_folder(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("started-again");
    let window = greet(&folder, before).await;
    press("cmd-n", window, before);
    assert!(shown(window, before).is_empty());
    send("Repeat what I said", window, before);
    wait_until_shown(&REMEMBERS_NOTHING, window, before).await;
    before.quit();

    let window = start(&folder, after);
    assert_eq!(shown(window, after), REMEMBERS_NOTHING);
}

#[gpui_kit::test]
async fn a_new_session_replaces_the_last_one_only_once_it_has_a_message(
    first: &mut TestAppContext,
    second: &mut TestAppContext,
    third: &mut TestAppContext,
) {
    let folder = Folder::new("changed-my-mind");
    let window = greet(&folder, first).await;
    press("cmd-n", window, first);
    first.quit();

    let window = start_in(&folder, second);
    assert!(shown(window, second).is_empty());
    second.quit();

    let window = start(&folder, third);
    assert_eq!(shown(window, third), GREETED);
}

#[gpui_kit::test]
async fn an_unsent_message_moves_to_the_new_session(cx: &mut TestAppContext) {
    let folder = Folder::new("unsent");
    let window = greet(&folder, cx).await;
    type_message("Repeat what I said", window, cx);
    press("cmd-n", window, cx);
    assert!(shown(window, cx).is_empty());
    assert_eq!(unsent_message(window, cx), "Repeat what I said");
}

#[gpui_kit::test]
async fn a_working_agent_is_not_left_for_a_new_session(cx: &mut TestAppContext) {
    for (request, working) in [
        (
            "Start writing",
            &["Start writing", "Once upon", "Working"][..],
        ),
        ("Watch for changes", &["Watch for changes", "Watching."]),
    ] {
        let folder = Folder::new(&format!("left-to-{}", request.replace(' ', "-")));
        let mut cx = cx.new_app();
        let window = start(&folder, &mut cx);
        open_folder(window, &folder, &mut cx);
        send(request, window, &mut cx);
        wait_until_shown(working, window, &mut cx).await;
        press("cmd-n", window, &mut cx);
        assert_eq!(shown(window, &mut cx), working);
        let agent = fs::read_to_string(folder.path().join("process-id")).expect("it started");
        assert!(is_running(&agent));
        cx.quit();
    }
}

async fn greet(folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    let window = start(folder, cx);
    open_folder(window, folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&GREETED, window, cx).await;
    window
}
