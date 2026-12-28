use agent_core::{Began, Changed, LiveSession, Preparation, Project, Sent, Storage, Worktree};
use providers::{Events, Provider};
use session_model::Entry;
use std::{
    env, fs,
    future::Future,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    pin::pin,
    process::{self, Command},
    ptr,
    rc::Rc,
    slice,
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
};

pub const SECRET: &str = "TOKEN=ferry";
pub const PATIENCE: Duration = Duration::from_secs(20);
const REPLACE_THE_BLOCKED: i32 = 3;
const ALL: u32 = !0;
const AGENT: &str = r#"#!/bin/sh
pwd > "$(dirname "$0")/worked-in"
cd "$(dirname "$0")"
echo "$@" >> arguments
read request
echo '{"type":"system","subtype":"init","session_id":"one"}'
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"Hello."}]}}'
while [ -e hold ]; do sleep 0.01; done
echo '{"type":"result","is_error":false}'
exec sleep 60
"#;

unsafe extern "C" {
    fn pthread_sigmask(how: i32, signals: *const u32, before: *mut u32) -> i32;
}

pub struct Folder(PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let folder = Self::without_commits(name);
        git(&folder.project(), "commit --quiet --allow-empty -m one");
        folder
    }

    pub fn without_commits(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("marimba-live-{}-{name}", process::id()));
        let folder = Self(folder);
        fs::create_dir_all(folder.project()).expect("the temporary folder is writable");
        git(&folder.project(), "init --quiet --initial-branch main");
        let agent = folder.path().join("agent");
        write_program(&agent, AGENT);
        folder
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn project(&self) -> PathBuf {
        self.0.join("ferry-api")
    }

    pub fn provider(&self) -> Rc<Provider> {
        Rc::new(Provider::at(self.0.join("agent")).expect("the agent thread starts"))
    }

    pub fn storage(&self) -> Storage {
        let opening = Storage::open(&self.0.join("sessions.sqlite")).expect("the file opens");
        opening.end_leftover_agents().expect("no agent is left")
    }

    pub fn worktree(&self, request: &str) -> Worktree {
        let project = Project::containing(&self.project()).expect("it is a repository");
        Worktree::new(project, &self.0.join("worktrees"), request)
    }

    pub fn last_worked_in(&self) -> PathBuf {
        let folder = fs::read_to_string(self.0.join("worked-in")).expect("the agent started");
        folder.trim_end().into()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

pub fn git(folder: &Path, command: &str) -> String {
    let mut git = Command::new("git");
    for variable in [
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_WORK_TREE",
    ] {
        git.env_remove(variable);
    }
    let output = git
        .args([
            "-c",
            "user.name=Ferry",
            "-c",
            "user.email=ferry@example.com",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(command.split(' '))
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {command}: {output:?}");
    let output = String::from_utf8(output.stdout).expect("it is text");
    output.trim_end().into()
}

pub fn request(number: usize, text: &str) -> Entry {
    Entry::Request {
        number,
        text: text.into(),
    }
}

pub fn send(request: &str, session: &mut LiveSession) -> Events {
    match session.send(request) {
        Some(Sent::ToANewAgent(events)) => events,
        Some(Sent::ToTheRunningAgent | Sent::OncePrepared(_)) | None => {
            panic!("it should start an agent")
        }
    }
}

pub fn finish_the_turn(session: &mut LiveSession, events: &mut Events) {
    while session.state().is_in_a_turn() {
        let news = wait_for(events.next()).expect("the agent is running");
        session.receive(news);
    }
}

pub fn wait_for<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Poll::Ready(value) = future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            return value;
        }
        assert!(Instant::now() < deadline, "it never happened");
        thread::sleep(Duration::from_millis(5));
    }
}

pub fn start(request: &str, folder: &Folder) -> (LiveSession, Preparation) {
    let worktree = folder.worktree(request);
    LiveSession::start(
        folder.provider(),
        folder.storage(),
        worktree,
        request.into(),
    )
}

pub fn finish(session: &mut LiveSession, preparation: Preparation) -> Events {
    match session.finish_preparing(preparation.run()) {
        Began::Working(events) => events,
        Began::Nothing(_) => panic!("{:?}", session.state().entries()),
    }
}

pub fn fail(session: &mut LiveSession, preparation: Preparation) -> Changed {
    match session.finish_preparing(preparation.run()) {
        Began::Nothing(changed) => changed,
        Began::Working(_) => panic!("it should not have started"),
    }
}

pub fn send_again(request: &str, session: &mut LiveSession) -> Preparation {
    match session.send(request) {
        Some(Sent::OncePrepared(preparation)) => preparation,
        Some(Sent::ToTheRunningAgent | Sent::ToANewAgent(_)) | None => {
            panic!("it should prepare the worktree")
        }
    }
}

pub fn give_it_a_remote(folder: &Folder) -> PathBuf {
    let upstream = folder.path().join("upstream");
    let project = folder.project();
    fs::rename(&project, &upstream).expect("the folder is ours");
    git(folder.path(), "clone --quiet upstream ferry-api");
    upstream
}

pub fn commit_file(repository: &Path, name: &str) {
    fs::write(repository.join(name), "").expect("the repository is writable");
    git(repository, &format!("add {name}"));
    git(repository, "commit --quiet -m two");
}

pub fn add_hook(repository: &Path, name: &str, script: &str) {
    let hook = repository.join(".git/hooks").join(name);
    fs::create_dir_all(hook.with_file_name("")).expect("the project is writable");
    write_program(&hook, script);
}

pub fn block_signals_as_the_apps_threads_do() {
    let blocked = unsafe { pthread_sigmask(REPLACE_THE_BLOCKED, &ALL, ptr::null_mut()) };
    assert_eq!(blocked, 0);
}

pub fn write_program(path: &Path, script: &str) {
    fs::write(path, script).expect("the folder is writable");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("it is our file");
}

pub fn only_notice(session: &LiveSession) -> String {
    let [notice] = session.setup_notices() else {
        panic!("{:?}", session.setup_notices());
    };
    [slice::from_ref(&notice.headline), &notice.details]
        .concat()
        .join("\n")
}

pub fn stop_once(has_started: impl Fn(&Path) -> bool, folder: &Folder) -> LiveSession {
    let (mut session, preparation) = start("Say hello", folder);
    let preparing = thread::Builder::new()
        .name("preparing".into())
        .spawn(|| {
            block_signals_as_the_apps_threads_do();
            preparation.run()
        })
        .expect("the thread starts");
    let deadline = Instant::now() + PATIENCE;
    while !has_started(&session.worktree().folder) {
        assert!(Instant::now() < deadline, "it never started");
        thread::sleep(Duration::from_millis(5));
    }
    let asked = Instant::now();
    session.stop_turn();
    let prepared = preparing.join().expect("the thread finishes");
    assert!(asked.elapsed() < Duration::from_secs(10));

    let Began::Nothing(stopped) = session.finish_preparing(prepared) else {
        panic!("it should have stopped");
    };
    assert_eq!(stopped.undelivered.as_deref(), Some("Say hello"));
    let expected = [request(1, "Say hello"), Entry::Stopped];
    assert_eq!(session.state().entries(), expected);
    assert!(session.is_resting());
    session
}

pub fn project(name: &str, ignored: &str) -> Folder {
    let folder = Folder::new(name);
    commit(&folder.project(), ".gitignore", ignored);
    folder
}

pub fn begin(folder: &Folder) -> LiveSession {
    let (mut session, preparation) = start("Say hello", folder);
    finish(&mut session, preparation);
    session
}

pub fn commit(repository: &Path, name: &str, contents: &str) {
    write_file(&repository.join(name), contents);
    git(repository, &format!("add {name}"));
    git(repository, "commit --quiet -m two");
}

pub fn write_file(file: &Path, contents: &str) {
    let folder = file.parent().expect("it is in a folder");
    fs::create_dir_all(folder).expect("the folder is writable");
    fs::write(file, contents).expect("the folder is writable");
}

pub fn set_permissions(path: &Path, permissions: u32) {
    let permissions = fs::Permissions::from_mode(permissions);
    fs::set_permissions(path, permissions).expect("it is ours");
}

pub fn link(target: impl AsRef<Path>, link: &Path) {
    symlink(target, link).expect("the folder is writable");
}

pub fn copied(session: &LiveSession) -> Vec<String> {
    let worktree = &session.worktree().folder;
    let copied = everything_in(worktree).into_iter();
    let copied = copied.filter(|file| file != ".git" && file != ".gitignore");
    copied.collect()
}

pub fn everything_in(folder: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut folders = vec![PathBuf::from(folder)];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).expect("it is a folder") {
            let entry = entry.expect("it can be read");
            let kind = entry.file_type().expect("it can be read");
            if entry.file_name() == ".git" && kind.is_dir() {
                continue;
            }
            if kind.is_dir() {
                folders.push(entry.path());
            } else {
                let path = entry.path();
                let path = path.strip_prefix(folder).expect("it is inside");
                files.push(path.to_str().expect("it is text").to_owned());
            }
        }
    }
    files.sort();
    files
}
