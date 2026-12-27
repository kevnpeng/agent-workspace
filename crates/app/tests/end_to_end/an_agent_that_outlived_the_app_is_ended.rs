use crate::driver::{Folder, is_running, open_folder, send, shown, start, wait_until};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{fs, process::Command};

struct KilledAfterwards(String);

impl Drop for KilledAfterwards {
    fn drop(&mut self) {
        kill(&self.0);
    }
}

#[gpui_kit::test]
async fn it_is_ended_before_its_session_can_go_on(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("outlived");
    let agent = leave_working("Keep working", &folder, before);
    let as_the_crash_left_it = folder.copy_of_what_is_saved("after-outliving");

    let window = start(&as_the_crash_left_it, after);
    assert!(!is_running(&agent), "the agent outlived reopening the app");
    assert!(
        folder.path().join("cleaned-up").exists(),
        "the agent had no chance to stop what it was running"
    );

    send("Repeat what I said", window, after);
    wait_until("the session never went on", || {
        is_shown("Keep working.", window, after)
    });
}

#[gpui_kit::test]
async fn an_unrelated_process_with_the_same_id_is_left_alone(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("reused-id");
    leave_working("Keep working", &folder, before);
    let as_the_crash_left_it = folder.copy_of_what_is_saved("after-reusing-the-id");
    let unrelated = Command::new("sleep").arg("600").spawn();
    let unrelated = KilledAfterwards(unrelated.expect("sleep runs").id().to_string());
    as_the_crash_left_it.change_what_is_saved(&format!(
        "UPDATE session SET process_id = {} WHERE process_id IS NOT NULL",
        unrelated.0
    ));

    let window = start(&as_the_crash_left_it, after);
    assert!(is_shown("Keep working", window, after));
    assert!(is_running(&unrelated.0));
}

#[gpui_kit::test]
async fn sessions_stay_closed_while_it_refuses_to_end(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
    after_killing_it: &mut TestAppContext,
) {
    let folder = Folder::new("refusing");
    let KilledAfterwards(agent) =
        &KilledAfterwards(leave_working("Refuse to stop", &folder, before));
    let as_the_crash_left_it = folder.copy_of_what_is_saved("after-refusing");

    let window = start(&as_the_crash_left_it, after);
    let [problem] = &shown(window, after)[..] else {
        panic!("only the problem should show");
    };
    let reason = format!("an agent from last time is still running (process {agent}).");
    assert!(problem.ends_with(&reason), "{problem}");
    assert!(is_running(agent));
    after.quit();

    kill(agent);
    wait_until("the agent survived", || !is_running(agent));
    let window = start(&as_the_crash_left_it, after_killing_it);
    assert!(is_shown("Refuse to stop", window, after_killing_it));
}

fn leave_working(request: &str, folder: &Folder, cx: &mut TestAppContext) -> String {
    let window = start(folder, cx);
    open_folder(window, folder, cx);
    send(request, window, cx);
    wait_until("the agent never got to work", || {
        is_shown("Working on it.", window, cx) && folder.path().join("working").exists()
    });
    cx.run_until_parked();
    let agent = fs::read_to_string(folder.path().join("process-id")).expect("the agent started");
    assert!(is_running(&agent));
    agent
}

fn kill(process_id: &str) {
    let killed = Command::new("kill").args(["-KILL", process_id]).output();
    killed.expect("kill runs");
}

fn is_shown(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    shown(window, cx).contains(&text.into())
}
