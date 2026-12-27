use super::*;
use gpui_kit::{ListOffset, TestAppContext, VisualTestContext};
use std::env;

const NARROWER_BY: Pixels = px(100.);

#[gpui_kit::test]
fn ten_thousand_messages_build_as_many_rows_as_a_hundred(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    let after_a_hundred = rows_built_after(100, cx);
    assert!((2..100).contains(&after_a_hundred), "{after_a_hundred}");
    assert_eq!(rows_built_after(10_000, cx), after_a_hundred);
}

fn rows_built_after(replies: usize, cx: &mut TestAppContext) -> usize {
    let provider = Provider::at("not-installed".into()).expect("the agent thread starts");
    let window = cx.add_window(|window, cx| {
        let mut conversation = Conversation::new(Rc::new(provider), env::temp_dir(), window, cx);
        let session = Session::start("one".into());
        let (agent, _) = conversation.provider.start(env::temp_dir(), "one".into());
        conversation.rows.reset(rows::count(&session));
        conversation.stage = Stage::Started {
            session,
            replies: FormattedReplies::default(),
            agent,
            _listening: Task::ready(()),
        };
        conversation.show(
            (1..=replies)
                .map(|number| Event::Replied(format!("Reply {number}.").into()))
                .collect(),
        );
        conversation.rows.scroll_to(ListOffset::default());
        conversation
    });
    let rows = window
        .read_with(cx, |conversation, _| conversation.rows.clone())
        .expect("the window is open");

    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let mut size = cx.update(|window, _| window.bounds().size);
    size.width -= NARROWER_BY;
    cx.simulate_resize(size);
    cx.run_until_parked();
    (0..rows.item_count())
        .filter(|row| rows.bounds_for_item(*row).is_some())
        .count()
}
