use crate::driver::{Folder, click, open_project, send, shown, start, wait_until_shown};
use gpui_kit::TestAppContext;
use std::{fs, os::unix::fs::PermissionsExt};

const GREETED: [&str; 2] = ["Say hello", "Hello."];
const HOOK_FAILED: [&str; 4] = [
    "The post-checkout hook failed",
    "This session's worktree may not be fully set up.",
    "The hook said: node not found",
    "Dismiss",
];

#[gpui_kit::test]
async fn a_setup_problem_shows_until_it_is_dismissed(cx: &mut TestAppContext) {
    let folder = Folder::new("failing-hook");
    let hook = folder.path().join(".git/hooks/post-checkout");
    fs::create_dir_all(hook.with_file_name("")).expect("the project is writable");
    fs::write(&hook, "#!/bin/sh\necho node not found >&2\nexit 1\n").expect("it is writable");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o700)).expect("it is our file");

    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Say hello", window, cx);
    wait_until_shown(&[&GREETED[..], &HOOK_FAILED].concat(), window, cx).await;
    click("dismiss setup 0", window, cx);
    assert_eq!(shown(window, cx), GREETED);
}
