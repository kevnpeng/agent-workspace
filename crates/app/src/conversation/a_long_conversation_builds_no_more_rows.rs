use super::*;
use gpui_kit::TestAppContext;
use std::{env, fs, process};

#[gpui_kit::test]
fn ten_thousand_messages_build_as_many_rows_as_a_hundred(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let after_a_hundred = rows_after(100, cx);
    let built = built(&after_a_hundred);
    assert!((2..100).contains(&built), "{built}");
    assert!(after_a_hundred.item_count() > 100);

    let after_ten_thousand = rows_after(10_000, cx);
    assert_eq!(self::built(&after_ten_thousand), built);
    let in_memory = after_ten_thousand.item_count();
    assert!(in_memory < 1_000, "{in_memory} rows are in memory");
}

fn built(rows: &ListState) -> usize {
    (0..rows.item_count())
        .filter(|row| rows.bounds_for_item(*row).is_some())
        .count()
}

fn rows_after(replies: usize, cx: &mut TestAppContext) -> ListState {
    let provider = Provider::at("not-installed".into()).expect("the agent thread starts");
    let folder = env::temp_dir().join(format!("marimba-{replies}-rows-{}", process::id()));
    let opening = Storage::open(&folder.join("sessions.sqlite")).expect("the storage opens");
    let storage = opening.end_leftover_agents().expect("no agent is left");
    let window = cx.add_window(|window, cx| {
        let session = (storage.new_session(), Session::start("one".into()));
        let mut conversation = Conversation::new(
            Rc::new(provider),
            storage,
            folder.clone(),
            session,
            window,
            cx,
        );
        let news = (1..=replies)
            .map(|number| Event::Replied(format!("Reply {number}.").into()))
            .collect();
        conversation.show(news, window, cx);
        conversation
    });
    let rows = window
        .read_with(cx, |conversation, _| conversation.rows.clone())
        .expect("the window is open");

    cx.run_until_parked();
    fs::remove_dir_all(&folder).expect("the folder is removed");
    rows
}
