use crate::driver::{
    Folder, is_in_view, open_project, press, quit, scroll_sessions, send, sessions_shown, start,
    type_message, unsent_message,
};
use agent_core::{Project, Storage, Worktree};
use gpui_kit::{TestAppContext, px};
use session_model::Session;
use std::time::{Duration, SystemTime};

const SESSIONS: u64 = 500;
const MOST_TEXTS: usize = 120;

#[gpui_kit::test]
fn a_long_list_draws_what_fits_and_keeps_the_open_session_in_view(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("many-sessions");
    save_sessions(&folder);
    let window = start(&folder, before);
    open_project(window, &folder, before);
    let listed = sessions_shown(window, before);
    assert_eq!(listed[..3], ["Sessions", "project", "Session 500"]);
    assert!(listed.len() < MOST_TEXTS, "{} texts", listed.len());

    for (key, expected) in [
        ("ctrl-tab", "Session 500"),
        ("ctrl-shift-tab", "Session 1"),
        ("ctrl-shift-tab", "Session 2"),
        ("ctrl-tab", "Session 1"),
        ("ctrl-tab", "Session 500"),
        ("ctrl-shift-tab", "Session 1"),
    ] {
        press(key, window, before);
        assert!(is_in_view(expected, window, before), "{expected} is hidden");
    }
    quit(before);

    let window = start(&folder, after);
    assert!(is_in_view("Session 1", window, after));
    send("Say hello", window, after);
    assert_eq!(sessions_shown(window, after)[2], "Session 1");
    assert!(is_in_view("Session 1", window, after));
}

#[gpui_kit::test]
fn scrolling_away_a_session_with_the_focus_keeps_the_keyboard_working(cx: &mut TestAppContext) {
    let folder = Folder::new("scrolled-focus");
    save_sessions(&folder);
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    press("shift-tab", window, cx);
    scroll_sessions(px(-10_000.), window, cx);
    type_message("Goes here", window, cx);
    assert_eq!(unsent_message(window, cx), "Goes here");
    press("ctrl-cmd-s", window, cx);
    assert!(sessions_shown(window, cx).is_empty());
}

fn save_sessions(folder: &Folder) {
    let opening = Storage::open(&folder.sessions()).expect("the file opens");
    let storage = opening.end_leftover_agents().expect("no agent is left");
    for number in 1..=SESSIONS {
        let mut session = Session::start(format!("Session {number}").into());
        session.close();
        session.mark_reviewed();
        storage.change_session(
            storage.new_session(),
            Worktree {
                project: Project::saved(folder.path().into()),
                folder: folder.worktrees().into(),
            },
            SystemTime::UNIX_EPOCH + Duration::from_secs(number),
            session.take_unsaved().expect("it has a message"),
        );
    }
    storage.write().expect("the sessions are saved");
}
