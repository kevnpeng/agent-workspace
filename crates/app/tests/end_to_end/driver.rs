mod folder;

pub use folder::Folder;

use agent_core::Project;
use app::Places;
use gpui_kit::{
    AnyWindowHandle, AppContext, ElementId, Modifiers, MouseDownEvent, MouseUpEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, SharedString, TestAppContext, VisualTestContext, Window,
    base::test_support::{TextSnapshot, texts},
    point, px,
    test::{TestAppContextExt, TestQueryExt, TestWindowExt},
};
use providers::Provider;
use std::{
    ops::Range,
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

pub const RESTS_AFTER: Duration = Duration::from_secs(2 * 60);

const PATIENCE: Duration = Duration::from_secs(10);
const TITLE_BAR: ElementId = ElementId::Name(SharedString::new_static("title-bar"));
const SESSIONS_COLUMN: ElementId = ElementId::Name(SharedString::new_static("sessions-column"));
const ENOUGH_TO_QUIT: usize = 1000;
const EXITING_OR_ZOMBIE: [char; 2] = ['E', 'Z'];

pub fn start(folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    start_with(fake_agent(), None, folder, cx)
}

pub fn start_in(folder: &Folder, cx: &mut TestAppContext) -> AnyWindowHandle {
    let project = Project::containing(folder.path()).expect("it is a repository");
    start_with(fake_agent(), Some(project), folder, cx)
}

fn fake_agent() -> PathBuf {
    env!("CARGO_BIN_EXE_fake-claude").into()
}

pub fn start_with(
    executable: PathBuf,
    opened_at_launch: Option<Project>,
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
    opened_at_launch: Option<Project>,
    folder: &Folder,
    cx: &mut TestAppContext,
) {
    let places = Places {
        sessions: folder.sessions(),
        worktrees: folder.worktrees(),
    };
    let provider = Provider::at(executable).expect("the agent thread starts");
    cx.executor().allow_parking();
    cx.dispatcher
        .scheduler()
        .set_timeout_ticks(ENOUGH_TO_QUIT..=ENOUGH_TO_QUIT);
    cx.update(|cx| app::start(cx, provider, places, opened_at_launch));
}

pub fn quit(cx: &mut TestAppContext) {
    cx.quit();
    cx.run_until_parked();
}

pub fn open_project(window: AnyWindowHandle, folder: &Folder, cx: &mut TestAppContext) {
    press("cmd-o", window, cx);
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
    press_at_once(&[key], window, cx);
}

pub fn press_at_once(keys: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    for key in keys {
        cx.update_window(window, |_, window, cx| window.press(key, cx))
            .expect("the window is open");
    }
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
        let shown = content(window);
        let shown: Vec<_> = shown.iter().map(TextSnapshot::text).collect();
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
    words(content, window, cx)
}

pub fn sessions_shown(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    words(sessions_column, window, cx)
}

pub fn title_shown(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<String> {
    words(title_bar, window, cx)
}

fn words(
    texts_in_part: impl FnOnce(&Window) -> Vec<TextSnapshot>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Vec<String> {
    cx.update_window(window, |_, window, _| {
        let texts = texts_in_part(window);
        texts.iter().map(|text| text.text().to_string()).collect()
    })
    .expect("the window is open")
}

pub fn wait_for_sessions(expected: &[&str], window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut listed = Vec::new();
    let deadline = Instant::now() + PATIENCE;
    while listed != expected {
        assert!(
            Instant::now() < deadline,
            "expected {expected:?}, but the column shows {listed:?}"
        );
        thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
        listed = sessions_shown(window, cx);
    }
}

pub fn is_in_view(session: &str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let height = window.viewport_size().height;
        sessions_column(window).iter().any(|shown| {
            let bounds = shown.bounds();
            shown.text() == session && bounds.top() >= px(0.) && bounds.bottom() <= height
        })
    })
    .expect("the window is open")
}

pub fn sides(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<Range<Pixels>> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let mut texts = texts(window);
        texts.retain(|shown| shown.text() == text);
        let bounds = texts.iter().map(TextSnapshot::bounds);
        bounds.map(|it| it.left()..it.right()).collect()
    })
    .expect("the window is open")
}

pub fn on_screen(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<(String, Pixels)> {
    cx.update_window(window, |_, window, _| {
        let height = window.bounds().size.height;
        content(window)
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
    let middle = cx
        .update_window(window, |_, window, _| window.bounds().size / 2.)
        .expect("the window is open");
    scroll_at(point(middle.width, middle.height), by, window, cx);
}

pub fn scroll_sessions(by: Pixels, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let on_the_list =
        first_letter("Sessions", sessions_column, window, cx) + point(px(0.), px(100.));
    scroll_at(on_the_list, by, window, cx);
}

fn scroll_at(
    position: Point<Pixels>,
    by: Pixels,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.simulate_event(ScrollEvent {
        position,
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

pub fn has_button(label: &str, window: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find_by_label(label).is_some()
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

pub fn click_session(title: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let position = first_letter(title, sessions_column, window, cx);
    click_at(position, window, cx);
}

pub fn click_text(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let position = first_letter(text, content, window, cx);
    click_at(position, window, cx);
}

fn click_at(position: Point<Pixels>, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.simulate_mouse_move(position, None, Modifiers::none());
    cx.simulate_click(position, Modifiers::none());
}

pub fn double_click_text(text: &str, window: AnyWindowHandle, cx: &mut TestAppContext) {
    let position = first_letter(text, content, window, cx);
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

fn first_letter(
    text: &str,
    texts_in_part: impl FnOnce(&Window) -> Vec<TextSnapshot>,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) -> Point<Pixels> {
    cx.update_window(window, |_, window, _| {
        let shown = texts_in_part(window);
        let shown = shown.iter().find(|shown| shown.text() == text);
        shown.expect("the text is shown").bounds().origin + point(px(5.), px(10.))
    })
    .expect("the window is open")
}

fn title_bar(window: &Window) -> Vec<TextSnapshot> {
    texts_in(&TITLE_BAR, window)
}

fn sessions_column(window: &Window) -> Vec<TextSnapshot> {
    texts_in(&SESSIONS_COLUMN, window)
}

fn texts_in(part: &ElementId, window: &Window) -> Vec<TextSnapshot> {
    let mut texts = texts(window);
    texts.retain(|text| text.path().contains(part));
    texts
}

fn content(window: &Window) -> Vec<TextSnapshot> {
    let mut texts = texts(window);
    texts.retain(|text| {
        let path = text.path();
        !path.contains(&TITLE_BAR) && !path.contains(&SESSIONS_COLUMN)
    });
    texts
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
