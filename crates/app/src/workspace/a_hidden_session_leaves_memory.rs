use super::*;
use agent_core::{Project, Storage};
use gpui_kit::{TestAppContext, WeakEntity, WindowHandle, test::TestWindowExt};
use session_model::{Activity, Entry};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    process::{self, Command},
    thread,
    time::{Duration, Instant},
};

const ALMOST_RESTS_AFTER: Duration = Duration::from_secs(2 * 60 - 1);
const PATIENCE: Duration = Duration::from_secs(10);
const FINISHES: &str = r#"#!/bin/sh
read request
echo '{"type":"system","subtype":"init","session_id":"one"}'
echo '{"type":"result","is_error":false}'
exec sleep 60
"#;
const MAKE_A_REPOSITORY: &str = "unset GIT_DIR GIT_COMMON_DIR GIT_INDEX_FILE GIT_WORK_TREE; git init --quiet project && git -C project -c user.name=Ferry -c user.email=ferry@example.com -c commit.gpgsign=false commit --quiet --allow-empty --message one";
const STOPS_HALFWAY: &str = r#"#!/bin/sh
read request
echo '{"type":"system","subtype":"init","session_id":"one"}'
while [ ! -e "$(dirname "$0")/exit" ]; do sleep 0.01; done
"#;

#[gpui_kit::test]
fn once_its_agent_rests(cx: &mut TestAppContext) {
    let folder = Folder::new("resting", FINISHES);
    let (_, hidden) = hide_a_session(&folder, Activity::Quiet, cx);
    cx.executor().advance_clock(ALMOST_RESTS_AFTER);
    assert!(hidden.upgrade().is_some());
    cx.executor().advance_clock(Duration::from_secs(1));
    assert!(hidden.upgrade().is_none());
}

#[gpui_kit::test]
fn once_its_last_words_are_saved(cx: &mut TestAppContext) {
    let folder = Folder::new("stopped", STOPS_HALFWAY);
    let (window, hidden) = hide_a_session(&folder, Activity::NeedsReview, cx);
    fs::write(folder.0.join("exit"), "").expect("the folder is writable");
    wait_until(cx, |_| hidden.upgrade().is_none());
    let saved = window.read_with(cx, |workspace, cx| {
        let storage = workspace.writer.read(cx).storage();
        storage.load(workspace.sessions.after(None).expect("it is listed"))
    });
    let saved = saved.expect("the window is open").expect("it loads");
    assert!(matches!(saved.latest[..], [_, Entry::Failure(_)]));
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, agent: &str) -> Self {
        let folder = env::temp_dir().join(format!("marimba-hidden-{}-{name}", process::id()));
        fs::create_dir_all(&folder).expect("the temporary folder is writable");
        let program = folder.join("agent");
        fs::write(&program, agent).expect("the folder is writable");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("it is our file");
        let made = Command::new("sh")
            .args(["-c", MAKE_A_REPOSITORY])
            .current_dir(&folder)
            .status();
        assert!(made.expect("sh runs").success());
        Self(folder)
    }

    fn project(&self) -> Project {
        Project::containing(&self.0.join("project")).expect("it is a repository")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn hide_a_session(
    folder: &Folder,
    listed_as: Activity,
    cx: &mut TestAppContext,
) -> (WindowHandle<Workspace>, WeakEntity<Conversation>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
    });
    cx.executor().allow_parking();
    let provider = Provider::at(folder.0.join("agent")).expect("the agent thread starts");
    let opening = Storage::open(&folder.0.join("sessions.sqlite")).expect("the storage opens");
    let last_time = LastTime::load(opening).expect("the storage is empty");
    let project = Some(folder.project());
    let worktrees = folder.0.join("worktrees");
    let window = cx.add_window(|window, cx| {
        Workspace::new(provider, last_time, worktrees, project, window, cx)
    });
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        window.input("one", cx);
        window.press("enter", cx);
    })
    .expect("the window is open");
    wait_until(cx, |cx| {
        let listed = window.read_with(cx, |workspace, cx| {
            workspace.writer.read(cx).storage().sessions()
        });
        let listed = listed.expect("the window is open");
        let listed = listed.expect("they are listed");
        listed.first().map(|session| session.activity) == Some(listed_as)
    });

    let hidden = window.update(cx, |workspace, window, cx| {
        let hidden = workspace.live[0].conversation.downgrade();
        workspace.show_new_session(folder.project(), window, cx);
        hidden
    });
    cx.run_until_parked();
    (window, hidden.expect("the window is open"))
}

fn wait_until(cx: &mut TestAppContext, is_done: impl Fn(&mut TestAppContext) -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !is_done(cx) {
        assert!(Instant::now() < deadline, "it never happened");
        thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
    }
}
