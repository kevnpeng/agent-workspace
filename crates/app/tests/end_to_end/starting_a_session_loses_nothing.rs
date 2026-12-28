use crate::driver::{
    Folder, open_project, press, quit, send, shown, start, start_in, title_shown, type_message,
    unsent_message, wait_until_shown,
};
use gpui_kit::{AnyWindowHandle, TestAppContext};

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
    quit(before);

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
    quit(first);

    let window = start_in(&folder, second);
    assert!(shown(window, second).is_empty());
    quit(second);

    let window = start(&folder, third);
    assert_eq!(shown(window, third), GREETED);
}

async fn greet(folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    let window = start(folder, cx);
    open_project(window, folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&GREETED, window, cx).await;
    window
}

#[gpui_kit::test]
async fn an_unsent_new_session_moves_to_the_folder_opened_next(cx: &mut TestAppContext) {
    let (first, second) = (
        Folder::called("first", "draft-1"),
        Folder::called("second", "draft-2"),
    );
    let window = greet(&first, cx).await;
    open_project(window, &second, cx);
    type_message("Repeat what I said", window, cx);

    press("ctrl-tab", window, cx);
    assert_eq!(title_shown(window, cx), ["Say hello", "first"]);
    assert_eq!(unsent_message(window, cx), "");
    press("cmd-n", window, cx);
    assert_eq!(title_shown(window, cx), ["New session", "first"]);
    assert_eq!(unsent_message(window, cx), "Repeat what I said");

    open_project(window, &second, cx);
    assert_eq!(title_shown(window, cx), ["New session", "second"]);
    press("enter", window, cx);
    wait_until_shown(&REMEMBERS_NOTHING, window, cx).await;
    assert_eq!(title_shown(window, cx), ["Repeat what I said", "second"]);
    assert!(second.path().join("process-id").exists());
}
