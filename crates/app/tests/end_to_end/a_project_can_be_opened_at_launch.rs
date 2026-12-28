use crate::driver::{
    Folder, open_project, press, send, sessions_shown, shown, start, start_in, title_shown,
    wait_until, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::fs;

#[gpui_kit::test]
async fn the_agent_works_on_the_project_given_at_launch(cx: &mut TestAppContext) {
    let folder = Folder::new("launched");
    let window = start_in(&folder, cx);

    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;

    let worktree = folder.last_worked_in();
    assert!(worktree.starts_with(folder.worktrees()), "{worktree:?}");
}

#[gpui_kit::test]
async fn sessions_of_one_project_work_apart_and_are_listed_together(cx: &mut TestAppContext) {
    let folder = Folder::new("apart");
    let window = start_in(&folder, cx);
    let mut worktrees = Vec::new();
    for request in ["Say hello 1", "Say hello 2"] {
        press("cmd-n", window, cx);
        send(request, window, cx);
        wait_until_shown(&[request, "Hello."], window, cx).await;
        worktrees.push(folder.last_worked_in());
    }
    assert_ne!(worktrees[0], worktrees[1]);
    let listed = sessions_shown(window, cx);
    assert_eq!(listed[..3], ["Sessions", "project", "Say hello 2"]);
    assert_eq!(listed.len(), 6);
}

#[gpui_kit::test]
fn a_folder_that_is_not_a_project_is_refused(cx: &mut TestAppContext) {
    let folder = Folder::new("not-a-project");
    fs::remove_dir_all(folder.path().join(".git")).expect("the repository is ours");
    let window = start(&folder, cx);
    let shown_before = shown(window, cx);
    open_project(window, &folder, cx);

    let (problem, reason) = cx.pending_prompt().expect("it says why");
    let name = folder.path().display().to_string();
    assert!(problem.contains(&name), "{problem}");
    assert!(reason.contains("not a git repository"), "{reason}");
    cx.simulate_prompt_answer("OK");
    assert_eq!(shown(window, cx), shown_before);
    assert!(title_shown(window, cx).is_empty());
}

#[gpui_kit::test]
async fn a_session_that_could_not_get_the_latest_code_says_so(cx: &mut TestAppContext) {
    let folder = Folder::new("not-fetched");
    folder.git(&["remote", "add", "origin", "/nowhere"]);
    let window = start_in(&folder, cx);

    send("Say hello", window, cx);
    wait_until("the notice never showed", || {
        cx.run_until_parked();
        let shown = shown(window, cx);
        shown[..2] == ["Say hello", "Hello."]
            && shown[2..]
                .iter()
                .any(|text| text.contains("has checked out"))
    });
}
