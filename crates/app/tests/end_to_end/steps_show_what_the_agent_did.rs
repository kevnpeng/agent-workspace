use crate::driver::{Folder, open_project, send, start, wait_until_shown};
use gpui_kit::TestAppContext;
use std::fs;

#[gpui_kit::test]
async fn each_step_shows_its_target_and_result(cx: &mut TestAppContext) {
    let folder = Folder::new("steps");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Use tools", window, cx);
    let finished = [
        &["Use tools"][..],
        &["Read", "2 files, searched once"],
        &["Edited", "backoff.ts", "+2", "−1"],
        &["Created", "notes.md", "+3"],
        &["Ran", "npm test …"],
        &["Subagent", "Find other callers", "done"],
        &["Used", "mcp__tracker__list"],
        &["Ran", "npm start", "failed"],
    ]
    .concat();
    let running = ["Running", "npm run build", "Working"];
    wait_until_shown(&[&finished[..], &running].concat(), window, cx).await;

    fs::write(folder.path().join("finish-tools"), "").expect("the folder is writable");
    let ran = ["Ran", "npm run build"];
    wait_until_shown(&[&finished[..], &ran].concat(), window, cx).await;
}

#[gpui_kit::test]
async fn a_redirected_write_names_the_file_that_changed(cx: &mut TestAppContext) {
    let folder = Folder::new("redirected");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Write asked.md", window, cx);
    let created = ["Write asked.md", "Created", "redirected.md", "+1"];
    wait_until_shown(&created, window, cx).await;
}
