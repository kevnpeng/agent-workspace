use session_model::{
    Action, Activity, Approval, AskedBy, Event, Outcome, SavedActivity, Session, StartedBy, Work,
};

#[test]
fn a_finished_turn_needs_a_review_until_it_gets_one() {
    let mut session = Session::start("one".into());
    assert_eq!(session.activity(), Activity::Working);
    session.apply(ended(StartedBy::User));
    assert_eq!(session.activity(), Activity::NeedsReview);
    assert_eq!(saved_as(&mut session), Some(SavedActivity::NeedsReview));

    session.mark_reviewed();
    assert_eq!(session.activity(), Activity::Quiet);
    assert_eq!(saved_as(&mut session), Some(SavedActivity::Quiet));

    session.apply(Event::TurnStarted);
    session.apply(ended(StartedBy::Agent));
    assert_eq!(session.activity(), Activity::NeedsReview);
}

#[test]
fn work_that_ended_early_needs_a_review_too() {
    let mut crashed = Session::start("one".into());
    crashed.apply(Event::AgentStopped {
        reason: "It crashed.".into(),
    });
    let mut closed = Session::start("one".into());
    closed.close();
    let mut in_the_background = reviewed();
    in_the_background.apply(Event::BackgroundTasks { running: 1 });
    in_the_background.close();
    for session in [closed, in_the_background] {
        assert_eq!(session.activity(), Activity::NeedsReview);
    }
    assert_eq!(crashed.activity(), Activity::Failed { needs_review: true });

    let mut idle = reviewed();
    idle.close();
    assert_eq!(idle.activity(), Activity::Quiet);
}

#[test]
fn a_failure_shows_until_the_session_goes_on() {
    let failed = |needs_review| Activity::Failed { needs_review };
    let mut session = Session::start("one".into());
    session.apply(Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Failed("It's busy.".into()),
    });
    assert_eq!(session.activity(), failed(true));
    session.mark_reviewed();
    assert_eq!(session.activity(), failed(false));

    session.send("two".into()).expect("the turn is over");
    assert_eq!(session.activity(), Activity::Working);
    session.apply(ended(StartedBy::User));
    session.mark_reviewed();
    assert_eq!(session.activity(), Activity::Quiet);
}

#[test]
fn a_review_matters_more_than_background_work_but_less_than_an_approval() {
    let mut session = Session::start("one".into());
    session.apply(Event::BackgroundTasks { running: 1 });
    session.apply(ended(StartedBy::User));
    assert_eq!(session.activity(), Activity::NeedsReview);
    assert_eq!(saved_as(&mut session), Some(SavedActivity::Working));
    session.apply(Event::TurnStarted);
    assert_eq!(session.activity(), Activity::Working);
    session.apply(ended(StartedBy::Agent));
    assert_eq!(session.activity(), Activity::NeedsReview);

    session.apply(Event::ApprovalRequested(approval()));
    assert_eq!(session.activity(), Activity::NeedsApproval);
    session.apply(Event::ApprovalWithdrawn { id: "a".into() });
    session.mark_reviewed();
    assert_eq!(session.activity(), Activity::Working);
}

fn reviewed() -> Session {
    let mut session = Session::start("one".into());
    session.apply(ended(StartedBy::User));
    session.mark_reviewed();
    session
}

fn ended(started_by: StartedBy) -> Event {
    Event::TurnEnded {
        started_by,
        outcome: Outcome::Finished,
    }
}

fn approval() -> Approval {
    Approval {
        id: "a".into(),
        step: "a".into(),
        asked_by: AskedBy::Agent,
        reason: None,
        action: Action::Work(Work::Run("make".into())),
        change: None,
        settings: vec![],
        for_session: vec![],
    }
}

fn saved_as(session: &mut Session) -> Option<SavedActivity> {
    let unsaved = session.take_unsaved()?;
    Some(unsaved.progress.activity)
}
