use super::*;
use crate::theme;
use agent_core::{Project, SessionSummary, Storage, Worktree};
use gpui_kit::{AppContext, ListOffset, TestAppContext, WindowHandle};
use providers::Provider;
use session_model::{Activity, Entry, SavedSession};
use std::{env, fs, path::PathBuf, process, rc::Rc, time::SystemTime};

#[gpui_kit::test]
fn ten_thousand_messages_build_as_many_rows_as_a_hundred(cx: &mut TestAppContext) {
    let after_a_hundred = rows_after(100, cx);
    let built = built(&after_a_hundred);
    assert!((2..100).contains(&built), "{built}");
    assert!(after_a_hundred.item_count() > 100);

    let after_ten_thousand = rows_after(10_000, cx);
    assert_eq!(self::built(&after_ten_thousand), built);
    let in_memory = after_ten_thousand.item_count();
    assert!(in_memory < 1_000, "{in_memory} rows are in memory");
}

#[gpui_kit::test]
fn only_a_reader_keeps_old_messages_in_memory(cx: &mut TestAppContext) {
    for (is_on_screen, is_kept) in [(true, true), (false, false)] {
        let folder = Folder::new(if is_on_screen { "read" } else { "hidden" });
        let window = conversation(&folder, cx);
        let mut show_more = || {
            let rows = window.update(cx, |conversation, window, cx| {
                conversation.is_on_screen = is_on_screen;
                conversation.show(replies(300), window, cx);
                conversation.rows.scroll_to(ListOffset::default());
                conversation.rows.clone()
            });
            cx.run_until_parked();
            rows.expect("the window is open").item_count()
        };
        show_more();
        let in_memory = show_more();
        assert_eq!(in_memory > 600, is_kept, "{in_memory}");
    }
}

fn built(rows: &ListState) -> usize {
    (0..rows.item_count())
        .filter(|row| rows.bounds_for_item(*row).is_some())
        .count()
}

fn rows_after(amount: usize, cx: &mut TestAppContext) -> ListState {
    let folder = Folder::new(&amount.to_string());
    let window = conversation(&folder, cx);
    let rows = window.update(cx, |conversation, window, cx| {
        conversation.show(replies(amount), window, cx);
        conversation.rows.clone()
    });
    cx.run_until_parked();
    rows.expect("the window is open")
}

fn replies(amount: usize) -> Vec<Event> {
    (1..=amount)
        .map(|number| Event::Replied(format!("Reply {number}.").into()))
        .collect()
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        Self(env::temp_dir().join(format!("marimba-rows-{}-{name}", process::id())))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn conversation(folder: &Folder, cx: &mut TestAppContext) -> WindowHandle<Conversation> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let provider = Provider::at("not-installed".into()).expect("the agent thread starts");
    let opening = Storage::open(&folder.0.join("sessions.sqlite")).expect("the storage opens");
    let storage = opening.end_leftover_agents().expect("no agent is left");
    cx.add_window(|window, cx| {
        let summary = SessionSummary {
            id: storage.new_session(),
            worktree: Worktree {
                project: Project::saved(folder.0.as_path().into()),
                folder: folder.0.as_path().into(),
            },
            title: "one".into(),
            last_message: SystemTime::now(),
            activity: Activity::Quiet,
        };
        let saved = SavedSession {
            requests: 1,
            latest: vec![Entry::Request {
                number: 1,
                text: "one".into(),
            }],
            ..SavedSession::default()
        };
        let session = LiveSession::restore(Rc::new(provider), storage.clone(), summary, saved);
        let writer = cx.new(|_| StorageWriter::new(storage));
        Conversation::new(session, writer, window, cx)
    })
}
