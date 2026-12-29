use crate::driver::{Folder, click, open_project, send, shown, start, wait_until_shown};
use gpui_kit::TestAppContext;

const GREETED: [&str; 2] = ["Say hello", "Hello."];
const NO_DEFAULT_BRANCH: [&str; 4] = [
    "Started from the project's current commit",
    "Marimba couldn't find origin's default branch.",
    "Git said: fatal: '/nowhere' does not appear to be a git repository",
    "Dismiss",
];
const HOOK_FAILED: [&str; 4] = [
    "The post-checkout hook failed",
    "This session's worktree may not be fully set up.",
    "The hook said: node not found",
    "Dismiss",
];

#[gpui_kit::test]
async fn each_setup_problem_shows_until_it_is_dismissed(cx: &mut TestAppContext) {
    let folder = Folder::new("failing-hook");
    folder.git(&["remote", "add", "origin", "/nowhere"]);
    folder.give_it_a_failing_hook();

    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Say hello", window, cx);
    let both = [&GREETED[..], &NO_DEFAULT_BRANCH, &HOOK_FAILED].concat();
    wait_until_shown(&both, window, cx).await;
    click("dismiss setup 0", window, cx);
    assert_eq!(shown(window, cx), [&GREETED[..], &HOOK_FAILED].concat());
    click("dismiss setup 0", window, cx);
    assert_eq!(shown(window, cx), GREETED);
}
