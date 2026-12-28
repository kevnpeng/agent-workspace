use crate::driver::{
    Folder, everything_shown_while_opening, is_running, open_folder, send, shown, start, wait_until,
};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{fs, process::Command, time::Duration};

const RESTS_AFTER: Duration = Duration::from_secs(2 * 60);

struct KilledAfterwards(String);

impl Drop for KilledAfterwards {
    fn drop(&mut self) {
        let killed = Command::new("kill").args(["-KILL", &self.0]).output();
        killed.expect("kill runs");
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
async fn it_is_ended_even_if_it_was_told_to_rest(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
) {
    let folder = Folder::new("lingering");
    let agent = leave_working("Finish but linger", &folder, before);
    wait_until("the turn never ended", || {
        let window = before.windows()[0];
        !is_shown("Working", window, before)
    });
    before.executor().advance_clock(RESTS_AFTER);
    wait_until("the agent was never told to rest", || {
        folder.path().join("told-once").exists()
    });
    before.run_until_parked();
    assert!(is_running(&agent));

    start(&folder.copy_of_what_is_saved("after-lingering"), after);
    assert!(!is_running(&agent), "the agent outlived reopening the app");
}

#[gpui_kit::test]
async fn the_window_says_so_while_it_is_being_stopped(
    before: &mut TestAppContext,
    after: &mut TestAppContext,
    with_nothing_to_stop: &mut TestAppContext,
) {
    let folder = Folder::new("stopping");
    leave_working("Keep working", &folder, before);
    let as_the_crash_left_it = folder.copy_of_what_is_saved("after-stopping");
    let stopping = vec!["Stopping Claude from last time\u{2026}".to_owned()];

    let screens = everything_shown_while_opening(&as_the_crash_left_it, after);
    assert!(screens.contains(&stopping), "{screens:?}");
    assert_eq!(screens.last().map(|last| &*last[0]), Some("Keep working"));
    after.quit();

    let screens = everything_shown_while_opening(&as_the_crash_left_it, with_nothing_to_stop);
    assert!(!screens.contains(&stopping), "{screens:?}");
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

fn is_shown(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    shown(window, cx).contains(&text.into())
}
