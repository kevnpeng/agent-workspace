use gpui_kit::{
    AnyWindowHandle, AppContext, Modifiers, MouseDownEvent, MouseUpEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    base::test_support::texts,
    point, px,
    test::{TestAppContextExt, TestQueryExt, TestWindowExt},
};
use providers::Provider;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command},
    thread,
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(10);
const ENOUGH_TO_QUIT: usize = 1000;
const EXITING_OR_ZOMBIE: [char; 2] = ['E', 'Z'];

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let temporary = env::temp_dir().join(format!("marimba-{}-{name}", process::id()));
        let path = temporary.join("project");
        fs::create_dir_all(&path).expect("the temporary folder is writable");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn copy_of_what_is_saved(&self, name: &str) -> Self {
        let copy = Self::new(name);
        let saved = copy.sessions().with_file_name("");
        fs::create_dir_all(&saved).expect("the temporary folder is writable");
        for file in fs::read_dir(self.sessions().with_file_name("")).expect("something is saved") {
            let file = file.expect("the folder is readable");
            fs::copy(file.path(), saved.join(file.file_name())).expect("the file is readable");
        }
        copy
    }

    pub fn change_what_is_saved(&self, change: &str) {
        let changed = Command::new("sqlite3")
            .arg(self.sessions())
            .arg(change)
            .status()
            .expect("sqlite3 runs");
        assert!(changed.success(), "{change}");
    }

    fn sessions(&self) -> PathBuf {
        self.temporary().join("data/sessions.sqlite")
    }

    fn temporary(&self) -> &Path {
        self.0.parent().expect("the project is in a folder")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(self.temporary()).ok();
    }
}

pub fn start(folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    start_with(fake_agent(), None, folder, cx)
}

pub fn start_in(folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    start_with(fake_agent(), Some(folder.path().to_owned()), folder, cx)
}

fn fake_agent() -> PathBuf {
    env!("CARGO_BIN_EXE_fake-claude").into()
}

pub fn start_with(
    executable: PathBuf,
    opened_at_launch: Option<PathBuf>,
    folder: &Folder,
    cx: &mut TestAppContext,
) -> AnyWindowHandle {
    launch(executable, opened_at_launch, folder, cx);
    cx.run_until_parked();
    let [window] = cx.windows()[..] else {
        panic!("the app should open one window");
    };
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    window
}

pub fn everything_shown_while_opening(
    folder: &Folder,
    cx: &mut TestAppContext,
) -> Vec<Vec<String>> {
    launch(fake_agent(), None, folder, cx);
    let mut screens = Vec::new();
    while cx.executor().tick() {
        if let [window] = cx.windows()[..] {
            screens.push(shown(window, cx));
        }
    }
    screens.dedup();
    screens
}

fn launch(
    executable: PathBuf,
    opened_at_launch: Option<PathBuf>,
    folder: &Folder,
    cx: &mut TestAppContext,
) {
    let sessions = folder.sessions();
    let provider = Provider::at(executable).expect("the agent thread starts");
    cx.executor().allow_parking();
    cx.dispatcher
        .scheduler()
        .set_timeout_ticks(ENOUGH_TO_QUIT..=ENOUGH_TO_QUIT);
    cx.update(|cx| app::start(cx, provider, sessions, opened_at_launch));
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
    let deadline = Instant::now() + PATIENCE;
    cx.wait_for(window, Duration::MAX, |window, _| {
        let shown = texts(window);
        let shown: Vec<_> = shown.iter().map(|text| text.text()).collect();
        let is_shown = shown == expected;
        assert!(
            is_shown || Instant::now() < deadline,
            "expected {expected:?}, but the window shows {shown:?}"
        );
        is_shown
    })
    .await;
}

pub fn shown(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    cx.update_window(window, |_, window, _| {
        texts(window)
            .iter()
            .map(|text| text.text().to_string())
            .collect()
    })
    .expect("the window is open")
}

pub fn on_screen(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<(String, Pixels)> {
    cx.update_window(window, |_, window, _| {
        let height = window.bounds().size.height;
        texts(window)
            .iter()
            .map(|text| (text.text().to_string(), text.bounds().top()))
            .filter(|(_, top)| (px(0.)..height).contains(top))
            .collect()
    })
    .expect("the window is open")
}

pub fn can_send(window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let send = window.try_find("send");
        send.is_some_and(|send| send.disabled() != Some(true))
    })
    .expect("the window is open")
}

pub fn scroll(by: Pixels, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut cx = VisualTestContext::from_window(window, cx);
    let middle = cx.update(|window, _| window.bounds().size / 2.);
    cx.simulate_event(ScrollEvent {
        position: point(middle.width, middle.height),
        delta: ScrollDelta::Pixels(point(px(0.), by)),
        ..ScrollEvent::default()
    });
    cx.run_until_parked();
}

pub fn frames_drawn(window: AnyWindowHandle, cx: &mut TestAppContext) -> u64 {
    cx.update_window(window, |_, window, _| {
        window
            .frame_duration_snapshot()
            .draw_duration_histogram
            .len()
    })
    .expect("the window is open")
}

pub fn wait_until(problem: &str, mut is_done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !is_done() {
        assert!(Instant::now() < deadline, "{problem}");
        thread::sleep(Duration::from_millis(10));
    }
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

pub fn click_text(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let position = first_letter(text, window, cx);
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.simulate_mouse_move(position, None, Modifiers::none());
    cx.simulate_click(position, Modifiers::none());
}

pub fn double_click_text(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let position = first_letter(text, window, cx);
    click_text(text, window, cx);
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.simulate_event(MouseDownEvent {
        position,
        click_count: 2,
        ..MouseDownEvent::default()
    });
    cx.simulate_event(MouseUpEvent {
        position,
        click_count: 2,
        ..MouseUpEvent::default()
    });
}

fn first_letter(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) -> Point<Pixels> {
    cx.update_window(window, |_, window, _| {
        let shown = texts(window);
        let shown = shown.iter().find(|shown| shown.text() == text);
        shown.expect("the text is shown").bounds().origin + point(px(5.), px(10.))
    })
    .expect("the window is open")
}

pub fn is_running(process_id: &str) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", process_id])
        .output()
        .expect("ps runs");
    let state = String::from_utf8_lossy(&output.stdout);
    let has_exited = state.trim().is_empty() || state.contains(EXITING_OR_ZOMBIE);
    !has_exited
}
