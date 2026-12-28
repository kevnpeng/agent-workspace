use session_model::{
    Action, AgentProcess, Entry, Event, Look, Outcome, Progress, SavedActivity, SavedSession,
    Session, StartedBy, Step, StepResult, StepState, Target, Work,
};
use std::sync::Arc;

#[test]
fn a_crash_says_why_and_the_next_message_goes_on() {
    let mut session = Session::start("one".into());
    session.apply(resumable());
    session.apply(crashed());

    assert_eq!(
        session.entries()[1..],
        [Entry::Failure("It crashed.".into())]
    );
    assert!(!session.is_in_a_turn());
    assert_eq!(session.send("two".into()), Ok(()));
    assert_eq!(session.resume_from(), Some(&"agent-1".into()));
}

#[test]
fn a_message_that_started_no_turn_is_handed_back_once() {
    let refused = Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Failed("It's full.".into()),
    };
    for end in [crashed(), refused, lost()] {
        let mut session = Session::start("one".into());
        assert_eq!(session.take_undelivered(), None);
        session.apply(end.clone());
        assert_eq!(session.take_undelivered(), Some("one".into()));
        assert_eq!(session.take_undelivered(), None);

        session.send("two".into()).expect("it is ready");
        session.apply(Event::TurnStarted);
        session.apply(end);
        assert_eq!(session.take_undelivered(), None);
    }
}

#[test]
fn a_session_its_agent_lost_starts_afresh() {
    let mut session = Session::restore(saved(SavedActivity::Quiet));
    session.send("eight".into()).expect("it is ready");
    session.apply(lost());
    assert_eq!(
        session.entries().last(),
        Some(&Entry::Failure("It's gone.".into()))
    );
    assert_eq!(session.resume_from(), None);
    let unsaved = session.take_unsaved().expect("it can't be resumed");
    assert_eq!(unsaved.progress.resume_from, None);
}

#[test]
fn an_agent_with_nothing_to_do_stops_quietly() {
    let mut session = answered();
    assert!(session.is_idle());
    assert_eq!(session.apply(crashed()), 1);
    assert_eq!(session.entries().len(), 1);
}

#[test]
fn an_agent_with_work_left_is_not_idle() {
    let mut session = Session::start("one".into());
    assert!(!session.is_idle());
    session.apply(started("npm start"));
    session.apply(Event::StepMovedToBackground {
        id: "npm start".into(),
    });
    session.apply(finished());
    assert!(!session.is_idle());

    let mut session = answered();
    session.apply(Event::BackgroundTasks { running: 1 });
    assert!(!session.is_idle());
    session.apply(Event::BackgroundTasks { running: 0 });
    assert!(session.is_idle());

    session.apply(Event::BackgroundTasks { running: 1 });
    session.apply(crashed());
    assert!(session.is_idle());
    assert_eq!(
        session.entries()[1..],
        [Entry::Failure("It crashed.".into())]
    );
}

#[test]
fn a_step_with_no_known_result_does_not_keep_its_agent() {
    let mut session = Session::start("one".into());
    session.apply(started("npm test"));
    session.apply(finished());
    assert!(session.is_idle());
}

#[test]
fn closing_in_the_middle_of_a_turn_says_it_was_stopped() {
    let mut session = Session::start("one".into());
    session.apply(Event::Writing("Once upon".into()));
    session.close();
    assert_eq!(
        session.entries()[1..],
        [Entry::Reply("Once upon".into()), Entry::Stopped]
    );
    let unsaved = session.take_unsaved().expect("nothing was saved yet");
    assert_eq!(unsaved.progress.activity, SavedActivity::NeedsReview);
}

#[test]
fn only_what_changed_needs_saving() {
    let mut session = Session::start("one".into());
    assert_eq!(positions(&mut session), [0]);
    assert!(session.take_unsaved().is_none());

    session.apply(started("npm test"));
    session.apply(Event::Writing("Once".into()));
    assert_eq!(positions(&mut session), [1]);
    session.apply(Event::Writing(" upon".into()));
    assert!(session.take_unsaved().is_none());
    session.apply(Event::Replied("Once upon a time.".into()));
    assert_eq!(positions(&mut session), [2]);
    session.apply(ended("npm test"));
    assert_eq!(positions(&mut session), [1]);

    session.apply(finished());
    let unsaved = session.take_unsaved().expect("the turn ended");
    assert!(unsaved.entries.is_empty());
    assert_eq!(unsaved.progress.activity, SavedActivity::NeedsReview);

    session.apply(resumable());
    let unsaved = session.take_unsaved().expect("it can be resumed");
    assert_eq!(unsaved.progress.resume_from, Some("agent-1".into()));
}

#[test]
fn the_last_agents_process_stays_saved_after_it_stops() {
    let process = AgentProcess {
        id: 7,
        started_at: 70,
    };
    let mut session = answered();
    session.take_unsaved();
    session.apply(Event::AgentStarted(process));
    let unsaved = session.take_unsaved().expect("the agent started");
    assert_eq!(unsaved.progress.agent, Some(process));

    session.send("two".into()).expect("it is ready");
    session.apply(crashed());
    let unsaved = session.take_unsaved().expect("the agent crashed");
    assert_eq!(unsaved.progress.agent, Some(process));
}

#[test]
fn background_work_counts_as_work_after_the_turn() {
    let mut session = answered();
    let mut saved_as = |running| {
        session.apply(Event::BackgroundTasks { running });
        session
            .take_unsaved()
            .map(|unsaved| unsaved.progress.activity)
    };
    assert_eq!(saved_as(1), Some(SavedActivity::Working));
    assert_eq!(saved_as(0), Some(SavedActivity::NeedsReview));
}

#[test]
fn a_session_that_was_never_closed_says_its_work_was_cut_off() {
    for (activity, added) in [
        (SavedActivity::Quiet, vec![]),
        (SavedActivity::NeedsReview, vec![]),
        (SavedActivity::Working, vec![Entry::CutOff]),
    ] {
        let was_cut_off = !added.is_empty();
        let mut session = Session::restore(saved(activity));
        assert!(!session.is_in_a_turn());
        assert_eq!(session.entries()[2..], added);
        assert_eq!(session.take_unsaved().is_some(), was_cut_off);
    }
}

#[test]
fn a_request_no_agent_ever_got_is_handed_back_after_reopening() {
    for (activity, added) in [
        (SavedActivity::Working, vec![Entry::Stopped]),
        (SavedActivity::NeedsReview, vec![]),
    ] {
        let mut session = Session::restore(SavedSession {
            progress: Progress {
                activity,
                ..Progress::default()
            },
            requests: 8,
            latest: vec![request(8)],
            ..SavedSession::default()
        });
        assert_eq!(session.entries()[1..], added);
        assert_eq!(session.take_undelivered(), Some("eight".into()));
    }
    let mut session = Session::restore(saved(SavedActivity::Working));
    assert_eq!(session.take_undelivered(), None);
}

#[test]
fn restored_sessions_count_on_from_where_they_were() {
    let mut session = Session::restore(saved(SavedActivity::Quiet));
    session.send("eight".into()).expect("it is ready");
    assert_eq!(session.entries()[2], request(8));
    assert_eq!(positions(&mut session), [102]);
    assert_eq!(session.apply(Event::Replied("Done.".into())), 3);
}

#[test]
fn older_entries_come_and_go_without_changing_the_rest() {
    let mut session = Session::restore(saved(SavedActivity::Quiet));
    session.add_older((1..=6).map(request).collect());
    assert_eq!(session.first_loaded(), 94);
    assert_eq!(session.entries()[6..8], [request(7), reply()]);

    assert_eq!(session.forget_all_but(2), 6);
    assert_eq!(session.forget_all_but(2), 0);
    assert_eq!(session.first_loaded(), 100);
    assert_eq!(session.entries(), [request(7), reply()]);
}

#[test]
fn nothing_running_or_unsaved_is_forgotten() {
    let mut session = Session::restore(saved(SavedActivity::Quiet));
    session.send("eight".into()).expect("it is ready");
    assert_eq!(session.forget_all_but(0), 2);

    session.take_unsaved();
    session.apply(started("npm start"));
    session.apply(Event::Replied("Started.".into()));
    session.take_unsaved();
    assert_eq!(session.forget_all_but(0), 1);
    session.apply(crashed());
    assert_eq!(session.entries()[0], step(StepResult::Stopped));
}

#[test]
fn a_late_result_for_a_forgotten_step_changes_nothing() {
    let mut session = Session::start("one".into());
    session.apply(started("npm start"));
    session.apply(finished());
    session.take_unsaved();
    assert_eq!(session.forget_all_but(1), 1);
    assert_eq!(session.apply(ended("npm start")), 0);
    assert_eq!(session.entries(), [step(StepResult::Done)]);

    session.send("two".into()).expect("it is ready");
    session.apply(started("npm test"));
    session.apply(finished());
    session.take_unsaved();
    session.forget_all_but(0);
    assert_eq!(session.apply(ended("npm test")), 0);
    assert!(session.take_unsaved().is_none());
}

#[test]
fn a_restored_look_is_left_as_it_was() {
    let look = Look::restore([(Target::File("deliver.ts".into()), StepResult::Unknown)]);
    let mut session = Session::restore(SavedSession {
        latest: vec![Entry::Look(look)],
        ..saved(SavedActivity::Quiet)
    });
    session.apply(Event::StepStarted {
        id: "a".into(),
        action: Action::Look(Target::Pattern("retry".into())),
    });
    session.apply(ended("a"));
    let expected = [
        (Target::File("deliver.ts".into()), StepResult::Unknown),
        (Target::Pattern("retry".into()), StepResult::Done),
    ]
    .map(|(target, result)| (target, StepState::Ended(result)));
    let [Entry::Look(look)] = session.entries() else {
        panic!("{:?}", session.entries());
    };
    let tries: Vec<_> = look
        .tries()
        .map(|(target, state)| (target.clone(), state.clone()))
        .collect();
    assert_eq!(tries, expected);
}

fn saved(activity: SavedActivity) -> SavedSession {
    SavedSession {
        progress: Progress {
            resume_from: Some("agent-1".into()),
            activity,
            agent: Some(AgentProcess {
                id: 7,
                started_at: 70,
            }),
        },
        requests: 7,
        first_loaded: 100,
        latest: vec![request(7), reply()],
    }
}

fn request(number: usize) -> Entry {
    let text: Arc<str> = if number == 8 { "eight" } else { "earlier" }.into();
    Entry::Request { number, text }
}

fn reply() -> Entry {
    Entry::Reply("Done.".into())
}

fn positions(session: &mut Session) -> Vec<usize> {
    let unsaved = session.take_unsaved().expect("something changed");
    unsaved.entries.into_keys().collect()
}

fn answered() -> Session {
    let mut session = Session::start("one".into());
    session.apply(finished());
    session
}

fn resumable() -> Event {
    Event::CanResume {
        from: "agent-1".into(),
    }
}

fn crashed() -> Event {
    Event::AgentStopped {
        reason: "It crashed.".into(),
    }
}

fn finished() -> Event {
    Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Finished,
    }
}

fn started(command: &str) -> Event {
    Event::StepStarted {
        id: command.into(),
        action: Action::Work(Work::Run(command.into())),
    }
}

fn lost() -> Event {
    Event::ConversationLost {
        reason: "It's gone.".into(),
    }
}

fn ended(command: &str) -> Event {
    Event::StepEnded {
        id: command.into(),
        result: StepResult::Done,
    }
}

fn step(result: StepResult) -> Entry {
    Entry::Step(Step {
        work: Work::Run("npm start".into()),
        state: StepState::Ended(result),
    })
}
