use gpui_kit::{
    AnyWindowHandle, AppContext, TestAppContext, VisualTestContext,
    base::test_support::texts,
    test::{TestAppContextExt, TestQueryExt, TestWindowExt},
};
use providers::Provider;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    time::Duration,
};

const PATIENCE: Duration = Duration::from_secs(10);

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let path = env::temp_dir().join(format!("marimba-{}-{name}", process::id()));
        fs::create_dir_all(&path).expect("the temporary folder is writable");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

pub fn start(cx: &mut TestAppContext) -> AnyWindowHandle {
    start_with(env!("CARGO_BIN_EXE_fake-claude").into(), cx)
}

pub fn start_with(executable: PathBuf, cx: &mut TestAppContext) -> AnyWindowHandle {
    let provider = Provider::at(executable).expect("the agent thread starts");
    cx.executor().allow_parking();
    cx.update(|cx| app::start(cx, provider));
    cx.run_until_parked();
    let [window] = cx.windows()[..] else {
        panic!("the app should open one window");
    };
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    window
}

pub fn open_folder(window: AnyWindowHandle, folder: &Folder, cx: &mut TestAppContext) {
    click("open-folder", window, cx);
    cx.simulate_path_prompt_response(|_| Some(vec![folder.path().to_owned()]));
    cx.run_until_parked();
}

pub fn send(message: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    type_message(message, window, cx);
    press("enter", window, cx);
}

pub fn type_message(message: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.input(message, cx))
        .expect("the window is open");
    cx.run_until_parked();
}

pub fn press(key: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| window.press(key, cx))
        .expect("the window is open");
    cx.run_until_parked();
}

pub fn click(button: &'static str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(button, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

pub async fn wait_until_shown(expected: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.wait_for(window, PATIENCE, |window, _| {
        let shown = texts(window);
        shown
            .iter()
            .map(|text| text.text())
            .eq(expected.iter().copied())
    })
    .await;
}

pub fn unsent_message(window: AnyWindowHandle, cx: &mut TestAppContext) -> String {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .find_by_label("Message Claude")
            .value()
            .expect("the message box has text")
            .to_owned()
    })
    .expect("the window is open")
}
