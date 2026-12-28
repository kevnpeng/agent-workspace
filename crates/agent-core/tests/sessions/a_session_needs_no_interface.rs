use crate::folder::{Folder, PATIENCE, finish, finish_the_turn, request, send, wait_for};
use agent_core::{LiveSession, Sent, Storage};
use providers::{Events, Provider};
use session_model::{Entry, SavedActivity};
use std::{fs, rc::Rc, thread, time::Duration, time::Instant};

#[test]
fn it_is_saved_rests_and_goes_on_where_it_stopped() {
    let folder = Folder::new("resting");
    let (provider, storage) = (folder.provider(), folder.storage());
    let asked = "Say hello\nplease";
    let (mut session, mut events) = start(asked, &folder, provider.clone(), storage.clone());
    finish_the_turn(&mut session, &mut events);
    let greeted = [request(1, asked), Entry::Reply("Hello.".into())];
    assert_eq!(session.state().entries(), greeted);

    session.mark_reviewed();
    session.save();
    storage.write().expect("it is saved");
    assert!(session.rests_after().is_some());
    assert!(!session.can_be_reloaded());
    session.rest();
    assert_eq!(session.rests_after(), None);
    assert!(session.can_be_reloaded());

    let summary = session.summary();
    assert_eq!(&*summary.title, "Say hello");
    let saved = storage.load(summary.id).expect("it loads");
    assert_eq!(saved.latest, greeted);
    assert_eq!(saved.progress.activity, SavedActivity::Quiet);

    let first_worked_in = folder.last_worked_in();
    let mut listed = storage.sessions().expect("they are listed");
    let listed = listed.pop().expect("it is listed");
    let mut reloaded = LiveSession::restore(provider, storage, listed, saved);
    let mut events = send("Again", &mut reloaded);
    finish_the_turn(&mut reloaded, &mut events);
    let went_on = [&greeted[..], &[request(2, "Again"), greeted[1].clone()]].concat();
    assert_eq!(reloaded.state().entries(), went_on);
    assert_eq!(&*reloaded.summary().title, "Say hello");
    assert_eq!(folder.last_worked_in(), first_worked_in);
    let arguments = fs::read_to_string(folder.path().join("arguments")).expect("the agent started");
    let resumed = arguments.lines().map(|line| line.contains("--resume one"));
    assert_eq!(resumed.collect::<Vec<_>>(), [false, true]);
}

#[test]
fn it_refuses_a_message_it_cannot_send() {
    let folder = Folder::new("refusing");
    let hold = folder.path().join("hold");
    fs::write(&hold, "").expect("the folder is writable");
    let (mut session, mut events) =
        start("Say hello", &folder, folder.provider(), folder.storage());
    assert!(session.send("Are you there?").is_none());
    assert_eq!(session.state().entries(), [request(1, "Say hello")]);
    session.rest();
    assert!(!session.is_resting());

    fs::remove_file(hold).expect("the agent is held");
    finish_the_turn(&mut session, &mut events);
    assert!(session.send(" \n").is_none());
    let sent = session.send("Are you there?");
    assert!(matches!(sent, Some(Sent::ToTheRunningAgent)));
}

#[test]
fn closing_it_stops_the_agent_and_saves_what_was_said() {
    let folder = Folder::new("closing");
    fs::write(folder.path().join("hold"), "").expect("the folder is writable");
    let storage = folder.storage();
    let (mut session, mut events) = start("Say hello", &folder, folder.provider(), storage.clone());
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

fn start(
    request: &str,
    folder: &Folder,
    provider: Rc<Provider>,
    storage: Storage,
) -> (LiveSession, Events) {
    let worktree = folder.worktree(request);
    let (mut session, preparation) =
        LiveSession::start(provider, storage, worktree, request.into());
    let events = finish(&mut session, preparation);
    (session, events)
}
