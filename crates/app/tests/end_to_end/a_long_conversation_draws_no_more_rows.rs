use crate::driver::{Folder, open_folder, press, scroll_up, send, shown, start, wait_until};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{fs, thread, time::Duration};

const LAST_LINES_TO_ARRIVE: Duration = Duration::from_millis(100);

#[gpui_kit::test]
fn ten_thousand_messages_draw_as_many_rows_as_a_hundred(cx: &mut TestAppContext) {
    let folder = Folder::new("long");
    let window = start(cx);
    open_folder(window, &folder, cx);

    let after_a_hundred = rows_after("Reply 100 times", &folder, window, cx);
    let after_ten_thousand = rows_after("Reply 10000 times", &folder, window, cx);

    assert_eq!(after_a_hundred.last(), Some(&"Reply 100.".into()));
    assert_eq!(after_ten_thousand.last(), Some(&"Reply 10000.".into()));
    assert!(after_a_hundred.len() < 100, "every row was drawn");
    assert_eq!(after_ten_thousand.len(), after_a_hundred.len());
}

#[gpui_kit::test]
fn new_text_does_not_move_someone_who_scrolled_up(cx: &mut TestAppContext) {
    let folder = Folder::new("scrolled");
    let window = start(cx);
    open_folder(window, &folder, cx);
    rows_after("Reply 100 times", &folder, window, cx);
    send("Build in the background", window, cx);
    wait_for_text("The build is running.", window, cx);
    scroll_up(window, cx);
    let reading = shown(window, cx);
    assert!(!reading.contains(&"The build is running.".into()));

    fs::write(folder.path().join("finish-building"), "").expect("the folder is writable");
    let followed_up = folder.path().join("followed-up");
    wait_until("the agent never followed up", || followed_up.exists());
    thread::sleep(LAST_LINES_TO_ARRIVE);
    cx.run_until_parked();
    assert_eq!(shown(window, cx), reading);

    send("Say hello", window, cx);
    wait_until("the message was never answered", || {
        press("enter", window, cx);
        shown(window, cx).contains(&"Hello.".into())
    });
    assert!(shown(window, cx).contains(&"The build failed.".into()));
}

fn rows_after(
    request: &str,
    folder: &Folder,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Vec<String> {
    let answered = folder.path().join("answered");
    send(request, window, cx);
    wait_until("the agent never answered", || {
        cx.run_until_parked();
        answered.exists()
    });
    fs::remove_file(answered).expect("the agent answered");
    wait_until("the turn never ended", || {
        cx.run_until_parked();
        !shown(window, cx).contains(&"Working".into())
    });
    shown(window, cx)
}

fn wait_for_text(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    wait_until("the text never appeared", || {
        cx.run_until_parked();
        shown(window, cx).contains(&text.into())
    });
}
