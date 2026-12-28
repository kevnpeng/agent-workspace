use crate::driver::{Folder, open_project, send, start};
use gpui_kit::{
    AppContext, TestAppContext, px, size,
    test::{TestAppContextExt, TestQueryExt, TestWindowExt},
};
use std::time::Duration;

#[gpui_kit::test]
async fn answers_fit_the_smallest_window(cx: &mut TestAppContext) {
    let folder = Folder::new("small-window");
    folder.git(&["remote", "add", "origin", "/nowhere"]);
    folder.give_it_a_failing_hook();
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let smallest = size(px(640.), px(400.));
    cx.simulate_window_resize(window, smallest);

    send("Ask about 200 folders", window, cx);
    cx.wait_for(window, Duration::MAX, |window, _| {
        window.try_find_by_label("Allow once").is_some()
    })
    .await;

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for button in ["Deny", "Allow for this session", "Allow once", "Stop"] {
            let bounds = window.find_by_label(button).bounds();
            assert!(
                bounds.bottom() <= smallest.height && bounds.right() <= smallest.width,
                "{button}: {bounds:?}"
            );
        }
    })
    .expect("the window is open");
}
