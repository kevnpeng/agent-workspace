use crate::driver::{
    Folder, open_folder, scroll, send, shown, start, wait_until, wait_until_shown,
};
use gpui_kit::{AnyWindowHandle, TestAppContext, px};

const GREETED: [&str; 2] = ["Say hello", "Hello."];
const NOT_SAVED: &str =
    "Marimba couldn't save this session: the disk is full. It will try again with the next change.";

#[gpui_kit::test]
async fn a_session_that_cannot_be_saved_says_so(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unsaved");
    ask("Say hello", "Hello.", &folder, before);
    before.quit();
    folder.change_what_is_saved(
        "CREATE TRIGGER full BEFORE INSERT ON entry BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
    );

    let window = start(&folder, after);
    assert_eq!(shown(window, after), GREETED);
    send("Say hello", window, after);
    let expected = [&GREETED[..], &GREETED, &[NOT_SAVED]].concat();
    wait_until_shown(&expected, window, after).await;
}

#[gpui_kit::test]
fn a_last_session_that_cannot_be_read_says_so(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unreadable");
    ask("Say hello", "Hello.", &folder, before);
    before.quit();
    folder.change_what_is_saved("UPDATE entry SET kind = 'song'");

    let window = start(&folder, after);
    let problem = "Marimba couldn't open your last session: the saved data is damaged (an entry has no known kind).";
    assert_eq!(shown(window, after), [problem]);
}

#[gpui_kit::test]
fn earlier_messages_that_cannot_be_read_say_so(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unreadable-earlier");
    ask("Reply 150 times", "Reply 150.", &folder, before);
    before.quit();
    folder.change_what_is_saved("DELETE FROM entry WHERE position = 5");

    let window = start(&folder, after);
    let problem =
        "Marimba couldn't load earlier messages: the saved data is damaged (an entry is missing).";
    assert!(!shown(window, after).contains(&problem.into()));
    wait_until("the problem never showed", || {
        scroll(px(1_000.), window, after);
        shown(window, after).contains(&problem.into())
    });
}

fn ask(request: &str, answer: &str, folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    let window = start(folder, cx);
    open_folder(window, folder, cx);
    send(request, window, cx);
    wait_until("the turn never ended", || {
        cx.run_until_parked();
        let shown = shown(window, cx);
        shown.contains(&answer.into()) && !shown.contains(&"Working".into())
    });
    window
}
