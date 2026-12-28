use crate::driver::{
    Folder, click, open_project, press, send, sessions_shown, start, type_message, unsent_message,
    wait_until_shown,
};
use gpui_kit::{AnyWindowHandle, TestAppContext};

#[gpui_kit::test]
async fn typing_goes_on_after_hiding_the_sessions(cx: &mut TestAppContext) {
    let folder = Folder::new("typing-after-hiding");
    let window = greet_twice(&folder, cx).await;
    click("sessions", window, cx);
    type_message("One ", window, cx);
    click("sessions", window, cx);
    type_message("two", window, cx);
    assert_eq!(unsent_message(window, cx), "One two");
}

#[gpui_kit::test]
async fn hiding_the_sessions_while_one_has_the_focus_keeps_the_shortcuts(cx: &mut TestAppContext) {
    let folder = Folder::new("hiding-the-focus");
    let window = greet_twice(&folder, cx).await;
    press("shift-tab", window, cx);
    press("ctrl-cmd-s", window, cx);
    assert!(sessions_shown(window, cx).is_empty());
    press("ctrl-cmd-s", window, cx);
    assert!(!sessions_shown(window, cx).is_empty());
    type_message("Goes here", window, cx);
    assert_eq!(unsent_message(window, cx), "Goes here");
}

async fn greet_twice(folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    let window = start(folder, cx);
    open_project(window, folder, cx);
    for request in ["Say hello 1", "Say hello 2"] {
        press("cmd-n", window, cx);
        send(request, window, cx);
        wait_until_shown(&[request, "Hello."], window, cx).await;
    }
    window
}
