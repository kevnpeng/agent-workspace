use crate::driver::{
    Folder, is_running, open_project, press, send, start, wait_until, wait_until_shown,
};
use gpui_kit::TestAppContext;
use std::fs;

#[gpui_kit::test]
async fn quitting_stops_an_agent_in_the_middle_of_a_turn(cx: &mut TestAppContext) {
    let folder = Folder::new("quitting");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    send("Keep working", window, cx);
    wait_until_shown(&["Keep working", "Working on it.", "Working"], window, cx).await;
    let agent = folder.last_agent();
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

#[gpui_kit::test]
async fn quitting_stops_the_agents_of_every_session(cx: &mut TestAppContext) {
    let folder = Folder::new("quitting-all");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let mut agents = Vec::new();
    for _ in 0..3 {
        press("cmd-n", window, cx);
        send("Keep working", window, cx);
        wait_until_shown(&["Keep working", "Working on it.", "Working"], window, cx).await;
        let agent = fs::read_to_string(folder.path().join("process-id"));
        agents.push(agent.expect("the agent started"));
    }
    assert!(agents.iter().all(|agent| is_running(agent)));

    cx.quit();

    wait_until("an agent outlived the app", || {
        !agents.iter().any(|agent| is_running(agent))
    });
}
