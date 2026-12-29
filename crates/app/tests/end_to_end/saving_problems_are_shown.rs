use crate::driver::{
    Folder, RESTS_AFTER, click_session, open_project, press, quit, scroll, send, shown, start,
    wait_until, wait_until_shown,
};
use gpui_kit::{AnyWindowHandle, TestAppContext, px};
use std::fs;

const GREETED: [&str; 2] = ["Say hello", "Hello."];
const DISK_IS_FULL: &str =
    "CREATE TRIGGER full BEFORE INSERT ON entry BEGIN SELECT RAISE(ABORT, 'the disk is full'); END";
const DISK_IS_FULL_UNTIL_ASKED_AGAIN: &str = "CREATE TRIGGER full BEFORE INSERT ON entry
    WHEN NEW.kind = 'reply' AND NOT EXISTS (SELECT 1 FROM entry WHERE text = 'Say hello again')
    BEGIN SELECT RAISE(ABORT, 'the disk is full'); END";
const NOT_SAVED: [&str; 2] = [
    "Your latest messages aren't saved",
    "Marimba couldn't save them: the disk is full. It will try again with the next change.",
];

#[gpui_kit::test]
async fn a_session_that_cannot_be_saved_says_so(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unsaved");
    ask("Say hello", "Hello.", &folder, before);
    quit(before);
    folder.change_what_is_saved(DISK_IS_FULL);

    let window = start(&folder, after);
    assert_eq!(shown(window, after), GREETED);
    send("Say hello", window, after);
    let expected = [&GREETED[..], &GREETED, &NOT_SAVED].concat();
    wait_until_shown(&expected, window, after).await;
}

#[gpui_kit::test]
async fn a_session_that_cannot_be_saved_is_kept_while_another_is_open(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unsaved-elsewhere");
    ask("Say hello", "Hello.", &folder, before);
    quit(before);
    folder.change_what_is_saved(DISK_IS_FULL);

    let window = start(&folder, after);
    send("Say hello", window, after);
    let expected = [&GREETED[..], &GREETED, &NOT_SAVED].concat();
    wait_until_shown(&expected, window, after).await;
    press("cmd-n", window, after);
    assert_eq!(shown(window, after), NOT_SAVED);
    after.executor().advance_clock(RESTS_AFTER);
    press("cmd-n", window, after);
    click_session("Say hello", window, after);
    assert_eq!(shown(window, after), expected);
}

#[gpui_kit::test]
async fn a_hidden_session_that_cannot_be_saved_says_so_until_it_is(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unsaved-while-hidden");
    ask("Say hello", "Hello.", &folder, before);
    quit(before);
    folder.change_what_is_saved(DISK_IS_FULL_UNTIL_ASKED_AGAIN);

    let window = start(&folder, after);
    press("cmd-n", window, after);
    send("Say hello when told", window, after);
    press("ctrl-tab", window, after);
    assert_eq!(shown(window, after), GREETED);
    fs::write(folder.path().join("told"), "").expect("the folder is writable");
    let expected = [&GREETED[..], &NOT_SAVED].concat();
    wait_until("the problem never showed", || {
        after.run_until_parked();
        shown(window, after) == expected
    });

    send("Say hello again", window, after);
    let expected = [&GREETED[..], &["Say hello again", "Hello."]].concat();
    wait_until_shown(&expected, window, after).await;
    click_session("Say hello when told", window, after);
    assert_eq!(shown(window, after), ["Say hello when told", "Hello."]);
}

#[gpui_kit::test]
fn a_last_session_that_cannot_be_read_says_so(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unreadable");
    ask("Say hello", "Hello.", &folder, before);
    quit(before);
    folder.change_what_is_saved("UPDATE entry SET kind = 'song'");

    let window = start(&folder, after);
    let problem = [
        "This session can't be opened",
        "Its saved messages are damaged. The files it changed are in its worktree, and your other sessions still work.",
        "Details: an entry has no known kind",
        "Show worktree in Finder",
    ];
    assert_eq!(shown(window, after), problem);
}

#[gpui_kit::test]
fn earlier_messages_that_cannot_be_read_say_so(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unreadable-earlier");
    ask("Reply 150 times", "Reply 150.", &folder, before);
    quit(before);
    folder.change_what_is_saved("DELETE FROM entry WHERE position = 5");

    let window = start(&folder, after);
    let problem = "Marimba couldn't load them: the saved data is damaged (an entry is missing).";
    assert!(!shown(window, after).contains(&problem.into()));
    wait_until("the problem never showed", || {
        scroll(px(1_000.), window, after);
        shown(window, after).contains(&problem.into())
    });
}

fn ask(request: &str, answer: &str, folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    let window = start(folder, cx);
    open_project(window, folder, cx);
    send(request, window, cx);
    wait_until("the turn never ended", || {
        cx.run_until_parked();
        let shown = shown(window, cx);
        shown.contains(&answer.into()) && !shown.contains(&"Working".into())
    });
    window
}
