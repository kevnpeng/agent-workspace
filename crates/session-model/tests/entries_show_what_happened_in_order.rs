use session_model::{
    Action, ChangeKind, Entry, Event, FileChange, Look, LookState, MemoryChange, Outcome, Problem,
    Session, StartedBy, Step, StepResult, StepState, Target, Work,
};

#[test]
fn the_finished_reply_replaces_the_text_written_so_far() {
    let mut session = Session::start("one".into());
    assert_eq!(session.apply(writing("\n\n")), 1);
    assert_eq!(session.apply(writing("Hel")), 1);
    assert_eq!(session.apply(writing("lo")), 1);
    assert_eq!(session.entries()[1..], [Entry::Writing("Hello".into())]);

    assert_eq!(session.apply(Event::Replied("Hello.".into())), 1);
    assert_eq!(session.apply(writing("Next")), 2);
    assert_eq!(
        session.entries()[1..],
        [Entry::Reply("Hello.".into()), Entry::Writing("Next".into())]
    );
}

#[test]
fn unfinished_text_is_kept_when_a_turn_is_cut_short() {
    let cut_short = Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Failed("The connection dropped.".into()),
    };
    let stopped = Event::SessionEnded {
        reason: "It stopped.".into(),
    };
    for (event, failure) in [
        (
            cut_short,
            Some(Entry::Failure("The connection dropped.".into())),
        ),
        (stopped, None),
    ] {
        let mut session = Session::start("one".into());
        session.apply(writing("Half a rep"));
        assert_eq!(session.apply(event), 1);
        let kept: Vec<_> = [Entry::Reply("Half a rep".into())]
            .into_iter()
            .chain(failure)
            .collect();
        assert_eq!(session.entries()[1..], kept);
    }
}

#[test]
fn a_failure_during_a_turn_keeps_the_text_before_it() {
    let mut session = Session::start("one".into());
    session.apply(writing("Half a rep"));
    let failed = Event::Failed("The rest is missing.".into());
    assert_eq!(session.apply(failed), 1);
    assert_eq!(session.apply(writing("Next")), 3);
    assert_eq!(
        session.entries()[1..],
        [
            Entry::Reply("Half a rep".into()),
            Entry::Failure("The rest is missing.".into()),
            Entry::Writing("Next".into()),
        ]
    );
}

#[test]
fn reads_and_searches_in_a_row_share_an_entry() {
    let mut session = Session::start("one".into());
    session.apply(started("a", read("deliver.ts")));
    session.apply(started("b", read("backoff.ts")));
    session.apply(started("c", read("deliver.ts")));
    session.apply(started("d", Action::Look(Target::Pattern("retry".into()))));
    session.apply(ended("a", StepResult::Done));
    session.apply(ended("b", StepResult::Failed));
    session.apply(ended("c", StepResult::Done));

    let [_, Entry::Look(look)] = session.entries() else {
        panic!("{:?}", session.entries());
    };
    assert_eq!(look.files(), [&"deliver.ts".into(), &"backoff.ts".into()]);
    assert_eq!(look.patterns(), [&"retry".into()]);
    assert_eq!(look.state(), LookState::Running);

    session.apply(ended("d", StepResult::Done));
    session.apply(Event::Replied("Found it.".into()));
    session.apply(started("e", read("deliver.ts")));
    let [_, Entry::Look(finished), Entry::Reply(_), Entry::Look(next)] = session.entries() else {
        panic!("{:?}", session.entries());
    };
    assert_eq!(finished.state(), unfinished(1, Problem::Failed));
    assert_eq!(next.state(), LookState::Running);
}

#[test]
fn a_memory_change_separates_what_came_before_it() {
    let compacted = Event::MemoryChanged(MemoryChange::Compacted);
    let mut session = Session::start("one".into());
    session.apply(started("a", read("deliver.ts")));
    session.apply(ended("a", StepResult::Done));
    assert_eq!(session.apply(compacted), 2);
    session.apply(started("b", read("backoff.ts")));
    session.apply(writing("Half a rep"));
    let cleared = Event::MemoryChanged(MemoryChange::Cleared);
    assert_eq!(session.apply(cleared), 4);

    let [
        _,
        Entry::Look(before),
        compacted,
        Entry::Look(after),
        text,
        cleared,
    ] = session.entries()
    else {
        panic!("{:?}", session.entries());
    };
    assert_eq!(before.files(), [&"deliver.ts".into()]);
    assert_eq!(*compacted, Entry::MemoryChange(MemoryChange::Compacted));
    assert_eq!(after.files(), [&"backoff.ts".into()]);
    assert_eq!(*text, Entry::Reply("Half a rep".into()));
    assert_eq!(*cleared, Entry::MemoryChange(MemoryChange::Cleared));
}

#[test]
fn a_step_can_end_after_its_turn() {
    let mut session = Session::start("one".into());
    let task = Work::Delegate("Find callers".into());
    session.apply(started("agent", Action::Work(task.clone())));
    let moved = Event::StepMovedToBackground { id: "agent".into() };
    assert_eq!(session.apply(moved), 1);
    session.apply(Event::Replied("I'll report back.".into()));
    session.apply(Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Finished,
    });
    assert_eq!(session.entries()[1], step(&task, StepState::Running));

    assert_eq!(session.apply(ended("agent", StepResult::Done)), 1);
    assert_eq!(
        session.entries()[1],
        step(&task, StepState::Ended(StepResult::Done))
    );
}

#[test]
fn a_step_whose_end_was_missed_has_an_unknown_result() {
    let command = Work::Run("npm test".into());
    for outcome in [
        Outcome::Finished,
        Outcome::Stopped,
        Outcome::Failed("The connection dropped.".into()),
    ] {
        let mut session = Session::start("one".into());
        session.apply(started("a", Action::Work(command.clone())));
        session.apply(started("b", read("deliver.ts")));
        session.apply(Event::Replied("All tests pass.".into()));
        let changed = session.apply(Event::TurnEnded {
            started_by: StartedBy::User,
            outcome,
        });

        assert_eq!(changed, 1);
        let [_, missed, Entry::Look(look), ..] = session.entries() else {
            panic!("{:?}", session.entries());
        };
        assert_eq!(
            *missed,
            step(&command, StepState::Ended(StepResult::Unknown))
        );
        assert_eq!(look.state(), unfinished(1, Problem::Unknown));
    }
}

#[test]
fn only_background_steps_keep_running_after_a_turn() {
    let command = Work::Run("npm test".into());
    let task = Work::Delegate("Find callers".into());
    let mut session = Session::start("one".into());
    session.apply(started("a", Action::Work(command.clone())));
    session.apply(started("agent", Action::Work(task.clone())));
    session.apply(Event::StepMovedToBackground { id: "agent".into() });
    session.apply(turn_finished());

    assert_eq!(
        session.entries()[1..],
        [
            step(&command, StepState::Ended(StepResult::Unknown)),
            step(&task, StepState::Running),
        ]
    );
}

#[test]
fn a_late_result_replaces_an_unknown_one() {
    let command = Work::Run("npm test".into());
    for missed in [turn_finished(), ended("a", StepResult::Unknown)] {
        let mut session = Session::start("one".into());
        session.apply(started("a", Action::Work(command.clone())));
        session.apply(missed);
        assert_eq!(session.apply(ended("a", StepResult::Failed)), 1);
        session.apply(ended("a", StepResult::Done));
        session.apply(Event::SessionEnded {
            reason: "It stopped.".into(),
        });
        assert_eq!(
            session.entries()[1],
            step(&command, StepState::Ended(StepResult::Failed))
        );
    }
}

#[test]
fn an_unknown_result_stays_unknown_when_the_session_ends() {
    let command = Work::Run("npm test".into());
    let mut session = Session::start("one".into());
    session.apply(started("a", Action::Work(command.clone())));
    session.apply(turn_finished());
    session.apply(Event::SessionEnded {
        reason: "It stopped.".into(),
    });
    assert_eq!(
        session.entries()[1],
        step(&command, StepState::Ended(StepResult::Unknown))
    );
}

#[test]
fn an_edit_becomes_what_it_changed() {
    let change = FileChange {
        file: "backoff.ts".into(),
        kind: ChangeKind::Edited,
        added: 2,
        removed: 1,
    };
    let mut session = Session::start("one".into());
    session.apply(started("a", Action::Work(Work::Edit("backoff.ts".into()))));
    session.apply(ended("a", StepResult::Changed(change.clone())));
    assert_eq!(
        session.entries()[1],
        step(
            &Work::Edit("backoff.ts".into()),
            StepState::Ended(StepResult::Changed(change))
        )
    );
}

#[test]
fn steps_stop_when_the_session_does() {
    let command = Work::Run("npm test".into());
    let mut session = Session::start("one".into());
    session.apply(started("a", Action::Work(command.clone())));
    session.apply(started("b", read("deliver.ts")));
    let changed = session.apply(Event::SessionEnded {
        reason: "It stopped.".into(),
    });
    assert_eq!(changed, 1);
    let [_, stopped, Entry::Look(look)] = session.entries() else {
        panic!("{:?}", session.entries());
    };
    assert_eq!(
        *stopped,
        step(&command, StepState::Ended(StepResult::Stopped))
    );
    assert_eq!(look.state(), unfinished(1, Problem::Stopped));
}

#[test]
fn an_end_with_no_start_changes_nothing() {
    let mut session = Session::start("one".into());
    session.apply(started("a", Action::Work(Work::Run("ls".into()))));
    session.apply(ended("a", StepResult::Done));
    let before = session.entries().to_vec();
    for id in ["a", "unknown"] {
        assert_eq!(session.apply(ended(id, StepResult::Failed)), 2);
    }
    assert_eq!(session.entries(), before);
}

#[test]
fn a_look_is_unfinished_where_every_try_went_wrong() {
    use StepResult::{Denied, Done, Failed, Stopped};
    let file = read("deliver.ts");
    let search = Action::Look(Target::Pattern("retry".into()));
    for (tries, expected) in [
        ([(&file, Failed), (&file, Done)], LookState::Done),
        ([(&file, Done), (&file, Failed)], LookState::Done),
        ([(&search, Failed), (&search, Done)], LookState::Done),
        (
            [(&file, Failed), (&file, Failed)],
            unfinished(1, Problem::Failed),
        ),
        (
            [(&file, Denied), (&file, Failed)],
            unfinished(1, Problem::Failed),
        ),
        (
            [(&file, Failed), (&search, Done)],
            unfinished(1, Problem::Failed),
        ),
        (
            [(&search, Failed), (&search, Failed)],
            unfinished(2, Problem::Failed),
        ),
        (
            [(&file, Denied), (&search, Denied)],
            unfinished(2, Problem::Denied),
        ),
        (
            [(&file, Denied), (&search, Stopped)],
            unfinished(2, Problem::Mixed),
        ),
    ] {
        let mut session = Session::start("one".into());
        for (id, (action, result)) in tries.iter().enumerate() {
            session.apply(started(&id.to_string(), (*action).clone()));
            session.apply(ended(&id.to_string(), result.clone()));
        }
        assert_eq!(look(&session).state(), expected, "{tries:?}");
    }
}

#[test]
fn a_look_being_tried_again_has_not_failed() {
    let mut session = Session::start("one".into());
    for id in ["a", "b"] {
        session.apply(started(id, read("deliver.ts")));
        assert_eq!(look(&session).state(), LookState::Running);
        session.apply(ended(id, StepResult::Failed));
        assert_eq!(look(&session).state(), unfinished(1, Problem::Failed));
    }
}

fn turn_finished() -> Event {
    Event::TurnEnded {
        started_by: StartedBy::User,
        outcome: Outcome::Finished,
    }
}

fn unfinished(targets: usize, problem: Problem) -> LookState {
    LookState::Unfinished { targets, problem }
}

fn look(session: &Session) -> &Look {
    match session.entries().last() {
        Some(Entry::Look(look)) => look,
        other => panic!("{other:?}"),
    }
}

fn step(work: &Work, state: StepState) -> Entry {
    Entry::Step(Step {
        work: work.clone(),
        state,
    })
}

fn writing(text: &str) -> Event {
    Event::Writing(text.into())
}

fn read(file: &str) -> Action {
    Action::Look(Target::File(file.into()))
}

fn started(id: &str, action: Action) -> Event {
    Event::StepStarted {
        id: id.into(),
        action,
    }
}

fn ended(id: &str, result: StepResult) -> Event {
    Event::StepEnded {
        id: id.into(),
        result,
    }
}
