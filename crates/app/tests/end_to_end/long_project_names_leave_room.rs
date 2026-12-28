use crate::driver::{Folder, open_project, send, sides, start, wait_until_shown};
use gpui_kit::{AppContext, TestAppContext, px};

#[gpui_kit::test]
async fn a_long_project_name_is_cut_short(cx: &mut TestAppContext) {
    let name = "long-name-".repeat(20);
    let folder = Folder::called(&name, "long-project-name");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;

    let window_width = cx
        .update_window(window, |_, window, _| window.viewport_size().width)
        .expect("the window is open");
    let titles = sides("Say hello", window, cx);
    assert!(titles.iter().all(|it| it.end - it.start > px(40.)));
    let projects = sides(&name, window, cx);
    let [in_the_title, in_the_list] = &projects[..] else {
        panic!("{projects:?}");
    };
    assert!(in_the_title.end < window_width, "{in_the_title:?}");
    assert!(in_the_list.end < px(240.), "{in_the_list:?}");
}
