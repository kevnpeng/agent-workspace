use agent_core::{LiveSession, Sent, Storage};
use providers::{Events, Provider};
use session_model::{Entry, SavedActivity};
use std::{
    env, fs,
    future::Future,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    pin::pin,
    process,
    rc::Rc,
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(20);
const AGENT: &str = r#"#!/bin/sh
echo "$@" >> arguments
read request
echo '{"type":"system","subtype":"init","session_id":"one"}'
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"Hello."}]}}'
while [ -e hold ]; do sleep 0.01; done
echo '{"type":"result","is_error":false}'
exec sleep 60
"#;

#[test]
fn it_is_saved_rests_and_goes_on_where_it_stopped() {
    let folder = Folder::new("resting");
    let (provider, storage) = (folder.provider(), folder.storage());
    let mut session =
        LiveSession::new(provider.clone(), storage.clone(), folder.0.as_path().into());
    assert!(session.summary().is_none());

    let mut events = send("  Say hello\nplease ", &mut session);
    finish_the_turn(&mut session, &mut events);
    let greeted = [
        request(1, "Say hello\nplease"),
        Entry::Reply("Hello.".into()),
    ];
    assert_eq!(session.state().entries(), greeted);

    session.mark_reviewed();
    session.save();
    storage.write().expect("it is saved");
    assert!(session.rests_after().is_some());
    assert!(!session.can_be_reloaded());
    session.rest();
    assert_eq!(session.rests_after(), None);
    assert!(session.can_be_reloaded());

    let summary = session.summary().expect("it has started");
    assert_eq!(&*summary.title, "Say hello");
    let saved = storage.load(summary.id).expect("it loads");
    assert_eq!(saved.latest, greeted);
    assert_eq!(saved.progress.activity, SavedActivity::Quiet);

    let mut reloaded = LiveSession::restore(provider, storage, summary, saved);
    let mut events = send("Again", &mut reloaded);
    finish_the_turn(&mut reloaded, &mut events);
    let went_on = [&greeted[..], &[request(2, "Again"), greeted[1].clone()]].concat();
    assert_eq!(reloaded.state().entries(), went_on);
    let summary = reloaded.summary().expect("it has started");
    assert_eq!(&*summary.title, "Say hello");
    let arguments = fs::read_to_string(folder.0.join("arguments")).expect("the agent started");
    let resumed = arguments.lines().map(|line| line.contains("--resume one"));
    assert_eq!(resumed.collect::<Vec<_>>(), [false, true]);
}

#[test]
fn it_refuses_a_message_it_cannot_send() {
    let folder = Folder::new("refusing");
    let hold = folder.0.join("hold");
    fs::write(&hold, "").expect("the folder is writable");
    let mut session = LiveSession::new(
        folder.provider(),
        folder.storage(),
        folder.0.as_path().into(),
    );
    assert!(session.send(" \n").is_none());
    assert!(!session.has_started());

    let mut events = send("Say hello", &mut session);
    assert!(session.send("Are you there?").is_none());
    assert_eq!(session.state().entries(), [request(1, "Say hello")]);
    session.rest();
    assert!(session.has_an_agent());

    fs::remove_file(hold).expect("the agent is held");
    finish_the_turn(&mut session, &mut events);
    let sent = session.send("Are you there?");
    assert!(matches!(sent, Some(Sent::ToTheRunningAgent)));
}

#[test]
fn closing_it_stops_the_agent_and_saves_what_was_said() {
    let folder = Folder::new("closing");
    fs::write(folder.0.join("hold"), "").expect("the folder is writable");
    let storage = folder.storage();
    let mut session = LiveSession::new(
        folder.provider(),
        storage.clone(),
        folder.0.as_path().into(),
    );
    let mut events = send("Say hello", &mut session);
    let expected = [request(1, "Say hello"), Entry::Reply("Hello.".into())];
    while session.state().entries() != expected {
        let news = wait_for(events.next()).expect("the agent is running");
        session.receive(news);
    }

    wait_for(session.close());
    storage.write().expect("it is saved");
    let id = session.id();
    let saved = storage.load(id).expect("it loads");
    assert_eq!(saved.latest, [&expected[..], &[Entry::Stopped]].concat());
    assert_eq!(saved.progress.activity, SavedActivity::NeedsReview);
    let agent = saved.progress.agent.expect("the agent was saved");
    let deadline = Instant::now() + PATIENCE;
    while platform::is_running(agent.id, agent.started_at) {
        assert!(Instant::now() < deadline, "the agent kept running");
        thread::sleep(Duration::from_millis(5));
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("marimba-live-{}-{name}", process::id()));
        fs::create_dir_all(&folder).expect("the temporary folder is writable");
        let agent = folder.join("agent");
        fs::write(&agent, AGENT).expect("the folder is writable");
        fs::set_permissions(&agent, fs::Permissions::from_mode(0o700)).expect("it is our file");
        Self(folder)
    }

    fn provider(&self) -> Rc<Provider> {
        Rc::new(Provider::at(self.0.join("agent")).expect("the agent thread starts"))
    }

    fn storage(&self) -> Storage {
        let opening = Storage::open(&self.0.join("sessions.sqlite")).expect("the file opens");
        opening.end_leftover_agents().expect("no agent is left")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn request(number: usize, text: &str) -> Entry {
    Entry::Request {
        number,
        text: text.into(),
    }
}

fn send(request: &str, session: &mut LiveSession) -> Events {
    match session.send(request) {
        Some(Sent::ToANewAgent(events)) => events,
        Some(Sent::ToTheRunningAgent) | None => panic!("it should start an agent"),
    }
}

fn finish_the_turn(session: &mut LiveSession, events: &mut Events) {
    while session.state().is_in_a_turn() {
        let news = wait_for(events.next()).expect("the agent is running");
        session.receive(news);
    }
}

fn wait_for<T>(future: impl Future<Output = T>) -> T {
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
