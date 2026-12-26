use session_model::{
    Action, Answer, Approval, AskedBy, Entry, Event, Grant, LookState, Outcome, Problem, Session,
    StartedBy, Step, StepResult, StepState, Target, Work,
};

const COMMAND: &str = "npm test";

#[test]
fn a_step_waits_until_it_is_allowed() {
    for answer in [Answer::AllowOnce, Answer::AllowForSession] {
        let mut session = asking();
        assert_eq!(last(&session), &step(StepState::Waiting));

        assert_eq!(
            session.answer("approval", answer),
            Some(approval("step", &run()))
        );
        assert_eq!(last(&session), &step(StepState::Running));
        assert_eq!(session.approvals(), []);
    }
}

#[test]
fn a_denied_step_is_denied_at_once_and_stays_that_way() {
    let mut session = asking();
    session.answer("approval", Answer::Deny);
    assert_eq!(last(&session), &step(StepState::Ended(StepResult::Denied)));

    session.apply(Event::AgentStopped {
        reason: "It crashed.".into(),
    });
    assert_eq!(
        session.entries()[1],
        step(StepState::Ended(StepResult::Denied))
    );
}

#[test]
fn a_look_waits_and_is_denied_like_any_other_step() {
    let mut session = asking_for(&Action::Look(Target::File("/elsewhere/a.rs".into())));
    assert_eq!(look(&session), LookState::Waiting);

    session.answer("approval", Answer::Deny);
    let denied = LookState::Unfinished {
        targets: 1,
        problem: Problem::Denied,
    };
    assert_eq!(look(&session), denied);
}

#[test]
fn an_approval_is_answered_once() {
    let mut session = asking();
    assert_eq!(session.answer("unknown", Answer::AllowOnce), None);
    assert!(session.answer("approval", Answer::AllowOnce).is_some());
    assert_eq!(session.answer("approval", Answer::AllowOnce), None);
}

#[test]
fn a_withdrawn_approval_can_no_longer_be_answered() {
    let mut session = asking();
    session.apply(Event::ApprovalWithdrawn {
        id: "approval".into(),
    });
    assert_eq!(session.answer("approval", Answer::AllowOnce), None);
    assert_eq!(last(&session), &step(StepState::Running));
}

#[test]
fn an_approval_from_background_work_outlives_the_turn() {
    let mut session = Session::start("one".into());
    session.apply(finished(Outcome::Finished));
    session.apply(Event::ApprovalRequested(approval(
        "a subagent's step",
        &run(),
    )));

    assert!(!session.is_in_a_turn());
    assert_eq!(session.approvals().len(), 1);
    assert!(session.answer("approval", Answer::AllowOnce).is_some());
}

#[test]
fn an_approval_goes_once_its_step_has_moved_on() {
    let moved = Event::StepMovedToBackground { id: "step".into() };
    for (event, state) in [
        (
            ended(StepResult::Failed),
            StepState::Ended(StepResult::Failed),
        ),
        (moved, StepState::Running),
        (
            finished(Outcome::Finished),
            StepState::Ended(StepResult::Unknown),
        ),
    ] {
        let mut session = asking();
        session.apply(event);
        assert_eq!(session.approvals(), []);
        assert_eq!(last(&session), &step(state));
    }
}

#[test]
fn nothing_waits_once_the_agent_has_stopped() {
    let mut session = asking();
    session.apply(Event::AgentStopped {
        reason: "It crashed.".into(),
    });
    assert_eq!(session.approvals(), []);
    assert_eq!(
        session.entries()[1],
        step(StepState::Ended(StepResult::Stopped))
    );
}

#[test]
fn what_was_allowed_for_the_session_is_remembered_once() {
    let mut session = asking();
    assert_eq!(session.allowed(), []);
    session.answer("approval", Answer::AllowOnce);
    assert_eq!(session.allowed(), []);
    for _ in 0..2 {
        session.apply(Event::ApprovalRequested(approval("step", &run())));
        session.answer("approval", Answer::AllowForSession);
        assert_eq!(session.allowed(), [Grant::Run(COMMAND.into())]);
    }

    session.apply(Event::AgentStopped {
        reason: "It crashed.".into(),
    });
    assert_eq!(session.allowed(), [Grant::Run(COMMAND.into())]);
}

#[test]
fn a_stopped_turn_says_so_and_takes_the_next_message() {
    let mut session = asking();
    session.apply(Event::ApprovalWithdrawn {
        id: "approval".into(),
    });
    session.apply(ended(StepResult::Stopped));
    session.apply(finished(Outcome::Stopped));

    assert_eq!(
        session.entries()[1..],
        [step(StepState::Ended(StepResult::Stopped)), Entry::Stopped]
    );
    assert_eq!(session.send("two".into()), Ok(()));
}

fn asking() -> Session {
    asking_for(&run())
}

fn asking_for(action: &Action) -> Session {
    let mut session = Session::start("one".into());
    session.apply(Event::StepStarted {
        id: "step".into(),
        action: action.clone(),
    });
    session.apply(Event::ApprovalRequested(approval("step", action)));
    session
}

fn approval(step: &str, action: &Action) -> Approval {
    Approval {
        id: "approval".into(),
        step: step.into(),
        asked_by: AskedBy::Agent,
        reason: None,
        action: action.clone(),
        change: None,
        settings: vec![],
        for_session: vec![Grant::Run(COMMAND.into())],
    }
}

fn run() -> Action {
    Action::Work(Work::Run(COMMAND.into()))
}

fn step(state: StepState) -> Entry {
    Entry::Step(Step {
        work: Work::Run(COMMAND.into()),
        state,
    })
}

fn ended(result: StepResult) -> Event {
    Event::StepEnded {
        id: "step".into(),
        result,
    }
}

fn finished(outcome: Outcome) -> Event {
    Event::TurnEnded {
        started_by: StartedBy::User,
        outcome,
    }
}

fn last(session: &Session) -> &Entry {
    session.entries().last().expect("the session has entries")
}

fn look(session: &Session) -> LookState {
    let Entry::Look(look) = last(session) else {
        panic!("{:?}", last(session));
    };
    look.state()
}
