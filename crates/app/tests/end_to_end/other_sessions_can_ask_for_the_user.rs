use crate::driver::{
    Folder, click, click_session, has_button, open_project, press, quit, send, sessions_shown,
    shown, start, wait_for_sessions, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::fs;

#[gpui_kit::test]
fn a_waiting_session_shows_even_when_the_list_is_hidden(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("asking-while-hidden");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Ask to run make", window, before);
    let listed = ["Sessions", "project", "Ask to run make", "approve"];
    wait_for_sessions(&listed, window, before);
    click("sessions", window, before);
    assert!(sessions_shown(window, before).is_empty());
    assert!(has_button("Show sessions", window, before));

    press("cmd-n", window, before);
    assert!(has_button("Show sessions, waiting for you", window, before));
    press("ctrl-cmd-s", window, before);
    assert!(has_button(
        "Ask to run make, project, approve",
        window,
        before
    ));
    assert!(has_button("Hide sessions", window, before));
    assert_eq!(sessions_shown(window, before), listed);
    press("ctrl-cmd-s", window, before);
    quit(before);

    let window = start(&folder, after);
    assert!(has_button("Show sessions", window, after));
}

#[gpui_kit::test]
async fn a_session_still_needs_a_review_after_reopening(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("unseen");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Say hello", window, before);
    wait_until_shown(&["Say hello", "Hello."], window, before).await;
    press("cmd-n", window, before);
    send("Start writing", window, before);
    press("ctrl-tab", window, before);
    fs::write(folder.path().join("finish-writing"), "").expect("the folder is writable");
    let hello = ["Say hello", "now"];
    let listed = [
        &["Sessions", "project", "Start writing", "review"],
        &hello[..],
    ]
    .concat();
    wait_for_sessions(&listed, window, before);
    quit(before);

    let window = start(&folder, after);
    assert_eq!(sessions_shown(window, after), listed);
    assert_eq!(shown(window, after), ["Say hello", "Hello."]);
    click_session("Start writing", window, after);
    wait_until_shown(&["Start writing", "Once upon a time."], window, after).await;
    let listed = [&["Sessions", "project", "Start writing", "now"], &hello[..]].concat();
    assert_eq!(sessions_shown(window, after), listed);
}

#[gpui_kit::test]
fn a_session_that_failed_says_so_until_it_goes_on(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("failed-elsewhere");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Fail", window, before);
    let listed = |status| ["Sessions", "project", "Fail", status];
    wait_for_sessions(&listed("failed"), window, before);
    quit(before);

    let window = start(&folder, after);
    assert_eq!(sessions_shown(window, after), listed("failed"));
    send("Say hello", window, after);
    wait_for_sessions(&listed("now"), window, after);
}

#[gpui_kit::test]
async fn a_session_cut_off_by_a_crash_needs_a_review(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("crashed");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Ask to run make", window, before);
    press("cmd-n", window, before);
    send("Say hello", window, before);
    let hello = ["Sessions", "project", "Say hello", "now"];
    let listed = [&hello[..], &["Ask to run make", "approve"]].concat();
    wait_for_sessions(&listed, window, before);
    press("ctrl-cmd-s", window, before);
    let as_the_crash_left_it = folder.copy_of_what_is_saved("crashed-and-reopened");

    let window = start(&as_the_crash_left_it, after);
    assert_eq!(shown(window, after), ["Say hello", "Hello."]);
    assert!(sessions_shown(window, after).is_empty());
    click("sessions", window, after);
    let listed = [&hello[..], &["Ask to run make", "review"]].concat();
    assert_eq!(sessions_shown(window, after), listed);
}

#[gpui_kit::test]
async fn a_damaged_session_does_not_keep_the_others_closed(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("damaged");
    let window = start(&folder, before);
    open_project(window, &folder, before);
    send("Say hello 1", window, before);
    wait_until_shown(&["Say hello 1", "Hello."], window, before).await;
    press("cmd-n", window, before);
    send("Say hello 2", window, before);
    wait_until_shown(&["Say hello 2", "Hello."], window, before).await;
    quit(before);
    folder.change_what_is_saved(
        "UPDATE entry SET kind = 'unknown' WHERE session = 2;
         UPDATE session SET activity = 'needs review' WHERE id = 2",
    );

    let window = start(&folder, after);
    let problem = [
        "This session can't be opened",
        "Its saved messages are damaged. The files it changed are in its worktree, and your other sessions still work.",
        "Details: an entry has no known kind",
        "Show worktree in Finder",
    ];
    assert_eq!(shown(window, after), problem);
    click_session("Say hello 1", window, after);
    wait_until_shown(&["Say hello 1", "Hello."], window, after).await;
    click_session("Say hello 2", window, after);
    wait_until_shown(&problem, window, after).await;
    press("ctrl-cmd-s", window, after);
    assert!(has_button("Show sessions", window, after));
    press("cmd-n", window, after);
    assert!(has_button("Show sessions", window, after));
}
