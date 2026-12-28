use crate::driver::{Folder, click_text, open_project, send, start, wait_until_shown};
use gpui_kit::{
    TestAppContext,
    http_client::{FakeHttpClient, Response},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[gpui_kit::test]
async fn an_image_is_never_loaded(cx: &mut TestAppContext) {
    let requests = Arc::new(AtomicUsize::new(0));
    let folder = Folder::new("images");
    let window = start(&folder, cx);
    cx.update(|cx| {
        let requests = requests.clone();
        cx.set_http_client(FakeHttpClient::create(move |_| {
            requests.fetch_add(1, Ordering::SeqCst);
            async { Ok(Response::builder().status(404).body(Default::default())?) }
        }));
    });
    open_project(window, &folder, cx);

    let request = "Reply with Sales: ![a chart](https://example.com/chart.png?secret=1)";
    send(request, window, cx);
    wait_until_shown(&[request, "Sales: "], window, cx).await;
    cx.run_until_parked();
    assert_eq!(requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
async fn only_web_links_open(cx: &mut TestAppContext) {
    let folder = Folder::new("links");
    let window = start(&folder, cx);
    open_project(window, &folder, cx);
    let links = [
        "[app](file:///System/Applications/Calculator.app)",
        "[settings](x-apple.systempreferences:)",
        "[file](src/main.rs)",
        "[site](https://example.com/docs)",
    ];
    let request = format!("Reply with {}", links.join("\n\n"));
    send(&request, window, cx);
    let shown = [&request, "app", "settings", "file", "site"];
    wait_until_shown(&shown, window, cx).await;

    for unopened in ["app", "settings", "file"] {
        click_text(unopened, window, cx);
        assert_eq!(cx.opened_url(), None, "{unopened}");
    }
    click_text("site", window, cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}
