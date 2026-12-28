use crate::driver::{Folder, open_project, send, start, wait_until_shown};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
async fn clearing_and_compacting_keep_the_conversation_and_say_what_is_lost(
    cx: &mut TestAppContext,
) {
    let folder = Folder::new("memory");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);

    send("Say hello", window, cx);
    let hello = ["Say hello", "Hello."];
    wait_until_shown(&hello, window, cx).await;

    send("/compact", window, cx);
    let compacted = [
        "/compact",
        "Compacted",
        "Claude now works from a summary of what's above this line",
    ];
    wait_until_shown(&[&hello[..], &compacted].concat(), window, cx).await;

    send("/clear", window, cx);
    let cleared = [
        "/clear",
        "Cleared",
        "Claude doesn't remember anything above this line",
    ];
    wait_until_shown(&[&hello[..], &compacted, &cleared].concat(), window, cx).await;

    send("Say hello", window, cx);
    wait_until_shown(
        &[&hello[..], &compacted, &cleared, &hello].concat(),
        window,
        cx,
    )
    .await;
}
