use crate::driver::{Folder, open_project, send, start, wait_until_shown};
use gpui_kit::TestAppContext;
use std::fs;

#[gpui_kit::test]
async fn steps_and_approvals_end_with_their_turn(cx: &mut TestAppContext) {
    let folder = Folder::new("missed");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Send nothing readable", window, cx);
    let asking = [
        &["Send nothing readable", "Reading", "deliver.ts"][..],
        &["Running", "npm test"],
        &["Reading", "1 file, searched once"],
        &["Run", "deploy", "waiting"],
        &["Run\u{a0}", "deploy", "?"],
        &["Deny", "Allow for this session", "Allow once"],
        &[
            "\u{201c}Allow for this session\u{201d} covers work in /elsewhere as if it were part of the project, and any command, sandboxed or not, starting with deploy.",
        ],
    ];
    wait_until_shown(&asking.concat(), window, cx).await;

    fs::write(folder.path().join("finish-the-turn"), "").expect("the folder is writable");
    let unknown = [
        &["Send nothing readable"][..],
        &["Read", "deliver.ts", "result unknown"],
        &["Run", "npm test", "result unknown"],
        &["Read", "1 file, searched once", "2 unknown"],
        &["Run", "deploy", "result unknown"],
        &["All 40 tests pass."],
    ];
    wait_until_shown(&unknown.concat(), window, cx).await;
}
