use crate::driver::{Folder, open_folder, send, start, wait_until_shown};
use gpui_kit::TestAppContext;
use std::{
    fs,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const ZOMBIE: char = 'Z';

#[gpui_kit::test]
async fn quitting_stops_an_agent_in_the_middle_of_a_turn(cx: &mut TestAppContext) {
    let folder = Folder::new("quitting");
    let window = start(cx);
    open_folder(window, &folder, cx);
    send("Keep working", window, cx);
    wait_until_shown(&["Keep working", "Working on it.", "Working"], window, cx).await;
    let agent = fs::read_to_string(folder.path().join("process-id")).expect("the agent started");
    wait_until("the agent never got to work", || {
        folder.path().join("working").exists()
    });
    assert!(is_running(&agent));

    cx.quit();

    wait_until("the agent outlived the app", || !is_running(&agent));
    assert!(
        folder.path().join("cleaned-up").exists(),
        "the agent had no chance to stop what it was running"
    );
}

fn wait_until(problem: &str, is_done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !is_done() {
        assert!(Instant::now() < deadline, "{problem}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn is_running(process_id: &str) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", process_id])
        .output()
        .expect("ps runs");
    let state = String::from_utf8_lossy(&output.stdout);
    let has_exited = state.trim().is_empty() || state.starts_with(ZOMBIE);
    !has_exited
}
