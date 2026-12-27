use session_model::{Entry, Event, Outcome, Session, StartedBy, Status};

const FINISHED_ANSWER: Event = Event::TurnEnded {
    started_by: StartedBy::User,
    outcome: Outcome::Finished,
};
const FINISHED_FOLLOW_UP: Event = Event::TurnEnded {
    started_by: StartedBy::Agent,
    outcome: Outcome::Finished,
};

#[test]
fn only_a_ready_session_takes_a_message() {
    let mut session = Session::start("one".into());
    assert_eq!(session.send("early".into()), Err("early".into()));

    session.apply(Event::TurnStarted);
    assert_eq!(session.send("early".into()), Err("early".into()));

    session.apply(FINISHED_ANSWER);
    assert_eq!(session.send("two".into()), Ok(()));
    assert_eq!(session.status(), &Status::Answering);
    assert_eq!(requests(&session), ["one", "two"]);
}

#[test]
fn a_follow_up_adds_to_the_latest_turn() {
    let mut session = answered("one");
    session.apply(Event::TurnStarted);
    assert_eq!(session.status(), &Status::FollowingUp);
    assert_eq!(session.send("early".into()), Err("early".into()));

    session.apply(Event::Replied("The build passed.".into()));
    session.apply(FINISHED_FOLLOW_UP);
    assert_eq!(session.status(), &Status::Ready);
    assert_eq!(requests(&session), ["one"]);
    assert_eq!(
        answers(&session),
        [&Entry::Reply("The build passed.".into())]
    );
}

#[test]
fn a_follow_up_that_overlaps_a_message_does_not_answer_it() {
    let mut session = answered("one");
    assert_eq!(session.send("two".into()), Ok(()));
    session.apply(Event::TurnStarted);
    session.apply(FINISHED_FOLLOW_UP);
    assert_eq!(session.status(), &Status::Answering);

    session.apply(Event::TurnStarted);
    session.apply(FINISHED_ANSWER);
    assert_eq!(session.status(), &Status::Ready);
}

#[test]
fn a_failed_turn_says_why_and_can_be_followed_by_another() {
    let mut session = Session::start("one".into());
    session.apply(Event::Replied("Looking.".into()));
    session.apply(Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Failed("The model is busy.".into()),
    });
    assert_eq!(
        answers(&session),
        [
            &Entry::Reply("Looking.".into()),
            &Entry::Failure("The model is busy.".into()),
        ]
    );
    assert_eq!(session.send("two".into()), Ok(()));
}

#[test]
fn a_failure_during_a_turn_does_not_end_it() {
    let mut session = Session::start("one".into());
    session.apply(Event::TurnStarted);
    session.apply(Event::Failed("A hook blocked this.".into()));
    assert_eq!(session.status(), &Status::Answering);

    session.apply(FINISHED_ANSWER);
    assert_eq!(session.status(), &Status::Ready);
    assert_eq!(
        session.entries()[1..],
        [Entry::Failure("A hook blocked this.".into())]
    );
}

#[test]
fn an_ended_session_stays_ended() {
    let ended = Status::Ended {
        reason: "It stopped.".into(),
    };
    let mut session = answered("one");
    session.apply(Event::SessionEnded {
        reason: "It stopped.".into(),
    });
    for event in [Event::TurnStarted, FINISHED_ANSWER, FINISHED_FOLLOW_UP] {
        session.apply(event);
        assert_eq!(session.status(), &ended);
    }
    assert_eq!(session.send("two".into()), Err("two".into()));
}

fn answered(request: &str) -> Session {
    let mut session = Session::start(request.into());
    session.apply(Event::TurnStarted);
    session.apply(FINISHED_ANSWER);
    session
}

fn requests(session: &Session) -> Vec<&str> {
    session
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            Entry::Request { text, .. } => Some(&**text),
            Entry::Writing(_)
            | Entry::Reply(_)
            | Entry::Look(_)
            | Entry::Step(_)
            | Entry::MemoryChange(_)
            | Entry::Stopped
            | Entry::Failure(_) => None,
        })
        .collect()
}

fn answers(session: &Session) -> Vec<&Entry> {
    session
        .entries()
        .iter()
        .filter(|entry| !matches!(entry, Entry::Request { .. }))
        .collect()
}
