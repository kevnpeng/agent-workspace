use crate::driver::{Folder, send, start_in, wait_until_shown};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn the_agent_works_in_the_folder_given_at_launch(cx: &mut TestAppContext) {
    let folder = Folder::new("launched");
    let window = start_in(&folder, cx);

    send("Say hello", window, cx);
    wait_until_shown(&["Say hello", "Hello."], window, cx).await;

    assert!(folder.path().join("process-id").exists());
}
