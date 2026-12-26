use crate::driver::{Folder, is_running, open_folder, send, start, wait_until, wait_until_shown};
use gpui_kit::TestAppContext;
use std::fs;

#[gpui_kit::test]
async fn quitting_stops_an_agent_in_the_middle_of_a_turn(cx: &mut TestAppContext) {
    let folder = Folder::new("quitting");
    let window = start(&folder, cx);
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
