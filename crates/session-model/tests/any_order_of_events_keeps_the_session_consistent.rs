use session_model::{
    Action, AgentProcess, Answer, Approval, AskedBy, Entry, Event, LookState, MemoryChange,
    Outcome, Problem, Session, StartedBy, StepResult, StepState, Target, Work,
};
use std::collections::BTreeMap;

const LONGEST_SEQUENCE: usize = 4;
const STEP: &str = "a";
const OTHER_STEP: &str = "b";
const APPROVAL: &str = "approval";
const OTHER_APPROVAL: &str = "other approval";

#[derive(Debug)]
enum Move {
    Send,
    AnswerApproval(Answer),
    Apply(Event),
}

macro_rules! events_of_every_kind {
    ($($kind:pat => [$($event:expr),+],)+) => {
        const _: fn(&Event) = |event| match event {
            $($kind => {})+
        };

        fn events() -> Vec<Event> {
            vec![$($($event),+),+]
        }
    };
}

events_of_every_kind! {
    Event::AgentStarted(_) => [Event::AgentStarted(AgentProcess { id: 7, started_at: 70 })],
    Event::CanResume { .. } => [Event::CanResume { from: "agent-1".into() }],
    Event::BackgroundTasks { .. } => [Event::BackgroundTasks { running: 1 }],
    Event::TurnStarted => [Event::TurnStarted],
    Event::Writing(_) => [Event::Writing("Hel".into())],
    Event::Replied(_) => [Event::Replied("Hello.".into())],
    Event::Blocked(_) => [Event::Blocked(Some("Tickets only please".into()))],
    Event::Failed(_) => [Event::Failed("A part is missing.".into())],
    Event::StepStarted { .. } => [
        started(STEP, run()),
        started(STEP, read()),
        started(OTHER_STEP, read())
    ],
    Event::StepEnded { .. } => [ended(STEP), ended(OTHER_STEP)],
    Event::StepMovedToBackground { .. } => [
        Event::StepMovedToBackground { id: STEP.into() }
    ],
    Event::ApprovalRequested(_) => [requested(APPROVAL), requested(OTHER_APPROVAL)],
    Event::ApprovalWithdrawn { .. } => [Event::ApprovalWithdrawn { id: APPROVAL.into() }],
    Event::MemoryChanged(_) => [Event::MemoryChanged(MemoryChange::Compacted)],
    Event::TurnEnded { .. } => [
        turn_ended(StartedBy::User, Outcome::Finished),
        turn_ended(StartedBy::User, Outcome::Stopped),
        turn_ended(StartedBy::User, Outcome::Blocked),
        turn_ended(StartedBy::Agent, Outcome::Failed("It's busy.".into()))
    ],
    Event::ConversationLost { .. } => [Event::ConversationLost { reason: "It is gone.".into() }],
    Event::AgentStopped { .. } => [Event::AgentStopped { reason: "It crashed.".into() }],
}

#[test]
fn any_order_of_events_keeps_the_session_consistent() {
    let moves: Vec<_> = [
        Move::Send,
        Move::AnswerApproval(Answer::Deny),
        Move::AnswerApproval(Answer::AllowOnce),
    ]
    .into_iter()
    .chain(events().into_iter().map(Move::Apply))
    .collect();

    let mut sequences = vec![Vec::new()];
    for _ in 0..LONGEST_SEQUENCE {
        sequences = sequences
            .iter()
            .flat_map(|earlier| {
                moves
                    .iter()
                    .map(move |next| [&earlier[..], &[next]].concat())
            })
            .collect();
        for sequence in &sequences {
            if let Some(problem) = problem_after(sequence) {
                let moves: Vec<_> = sequence.iter().map(|next| format!("{next:?}")).collect();
                panic!("{problem}, after:\n{}", moves.join("\n"));
            }
        }
    }
}

fn problem_after(sequence: &[&Move]) -> Option<&'static str> {
    let (last, earlier) = sequence.split_last()?;
    let mut session = Session::start("one".into());
    let mut saved = BTreeMap::new();
    for earlier in earlier {
        play(earlier, &mut session);
        save(&mut session, &mut saved);
    }
    let before = session.entries().to_vec();
    let approvals_before = session.approvals().to_vec();
    let reported = play(last, &mut session);
    save(&mut session, &mut saved);

    let entries = session.entries();
    let approvals = session.approvals();
    let first_changed = first_difference(&before, entries);
    let ends_every_step =
        ends_a_turn(last) && !earlier.iter().any(|earlier| moves_to_background(earlier));
    let (latest, settled) = entries.split_last()?;
    [
        (
            finished_entry_changed(&before, entries, last),
            "a finished entry changed or disappeared",
        ),
        (
            settled.iter().any(is_being_written),
            "text above the last entry is still being written",
        ),
        (
            starts_or_ends_a_turn(last) && is_being_written(latest),
            "text is still being written after its turn",
        ),
        (
            stops_the_agent(last) && entries.iter().any(is_unfinished),
            "an entry is unfinished after its agent stopped",
        ),
        (
            session.is_idle() && (entries.iter().any(is_in_progress) || !approvals.is_empty()),
            "an agent with work left looks idle",
        ),
        (
            entries.iter().enumerate().any(|(position, entry)| {
                !is_being_written(entry) && saved.get(&position) != Some(entry)
            }),
            "a change was never handed over to be saved",
        ),
        (
            approvals.is_empty() && entries.iter().any(is_waiting),
            "a step waits for an approval nobody can give",
        ),
        (
            approvals_before.iter().any(|approval| {
                !answers(last, approval)
                    && !outdates(last, approval)
                    && !(ends_a_turn(last) && was_part_of_the_turn(earlier, &approval.step))
                    && !approvals.contains(approval)
            }),
            "an approval disappeared before it was answered",
        ),
        (
            approvals.iter().any(|approval| outdates(last, approval)),
            "the end of a step or agent left its approval waiting",
        ),
        (
            ends_every_step && entries.iter().any(is_unfinished),
            "a step outlived its turn without moving to the background",
        ),
        (
            ends_every_step && before.iter().any(is_waiting) && !approvals.is_empty(),
            "the end of a turn left an approval waiting",
        ),
        (
            reported.is_some_and(|reported| first_changed.is_some_and(|first| first < reported)),
            "an entry changed before the first one reported",
        ),
    ]
    .into_iter()
    .find_map(|(is_broken, problem)| is_broken.then_some(problem))
}

fn play(next: &Move, session: &mut Session) -> Option<usize> {
    match next {
        Move::Send => {
            session.send("two".into()).ok();
            None
        }
        Move::AnswerApproval(answer) => {
            session.answer(APPROVAL, *answer);
            None
        }
        Move::Apply(event) => Some(session.apply(event.clone())),
    }
}

fn save(session: &mut Session, saved: &mut BTreeMap<usize, Entry>) {
    if let Some(unsaved) = session.take_unsaved() {
        assert!(
            !unsaved.entries.values().any(is_being_written),
            "writing is handed over"
        );
        saved.extend(unsaved.entries);
    }
}

fn first_difference(before: &[Entry], after: &[Entry]) -> Option<usize> {
    let shared = before.len().min(after.len());
    (0..shared)
        .find(|&index| before[index] != after[index])
        .or((before.len() != after.len()).then_some(shared))
}

fn finished_entry_changed(before: &[Entry], after: &[Entry], last: &Move) -> bool {
    let gives_a_result = matches!(
        last,
        Move::Apply(Event::StepEnded { .. }) | Move::AnswerApproval(Answer::Deny)
    );
    before.iter().enumerate().any(|(index, entry)| {
        let can_grow = matches!(entry, Entry::Look(_)) && index == before.len() - 1;
        let can_be_corrected = gives_a_result && is_unknown(entry);
        !can_grow && !can_be_corrected && !is_unfinished(entry) && after.get(index) != Some(entry)
    }) || after.len() < before.len()
}

fn stops_the_agent(last: &Move) -> bool {
    matches!(
        last,
        Move::Apply(Event::AgentStopped { .. } | Event::ConversationLost { .. })
    )
}

fn is_being_written(entry: &Entry) -> bool {
    matches!(entry, Entry::Writing(_))
}

fn is_unfinished(entry: &Entry) -> bool {
    match entry {
        Entry::Writing(_) => true,
        Entry::Look(look) => match look.state() {
            LookState::Running | LookState::Waiting => true,
            LookState::Done | LookState::Unfinished { .. } => false,
        },
        Entry::Step(step) => match step.state {
            StepState::Running | StepState::Waiting => true,
            StepState::Ended(_) => false,
        },
        Entry::Request { .. }
        | Entry::Reply(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => false,
    }
}

fn is_in_progress(entry: &Entry) -> bool {
    is_unfinished(entry) && !is_being_written(entry)
}

fn is_unknown(entry: &Entry) -> bool {
    match entry {
        Entry::Look(look) => matches!(
            look.state(),
            LookState::Unfinished {
                problem: Problem::Unknown | Problem::Mixed,
                ..
            }
        ),
        Entry::Step(step) => step.state == StepState::Ended(StepResult::Unknown),
        Entry::Request { .. }
        | Entry::Writing(_)
        | Entry::Reply(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => false,
    }
}

fn is_waiting(entry: &Entry) -> bool {
    match entry {
        Entry::Look(look) => look.state() == LookState::Waiting,
        Entry::Step(step) => step.state == StepState::Waiting,
        Entry::Request { .. }
        | Entry::Writing(_)
        | Entry::Reply(_)
        | Entry::MemoryChange(_)
        | Entry::Stopped
        | Entry::CutOff
        | Entry::Blocked(_)
        | Entry::Failure(_) => false,
    }
}

fn starts_or_ends_a_turn(last: &Move) -> bool {
    matches!(last, Move::Apply(Event::TurnStarted)) || ends_a_turn(last)
}

fn ends_a_turn(last: &Move) -> bool {
    matches!(last, Move::Apply(Event::TurnEnded { .. }))
}

fn moves_to_background(last: &Move) -> bool {
    matches!(last, Move::Apply(Event::StepMovedToBackground { .. }))
}

fn was_part_of_the_turn(earlier: &[&Move], step: &str) -> bool {
    let latest = earlier.iter().rev().find_map(|earlier| match earlier {
        Move::Apply(Event::StepStarted { id, .. }) if **id == *step => Some(true),
        Move::Apply(Event::StepMovedToBackground { id }) if **id == *step => Some(false),
        Move::Send | Move::AnswerApproval(_) | Move::Apply(_) => None,
    });
    latest == Some(true)
}

fn answers(last: &Move, approval: &Approval) -> bool {
    match last {
        Move::AnswerApproval(_) => *approval.id == *APPROVAL,
        Move::Apply(Event::ApprovalWithdrawn { id }) => approval.id == *id,
        Move::Send | Move::Apply(_) => false,
    }
}

fn outdates(last: &Move, approval: &Approval) -> bool {
    match last {
        Move::Apply(Event::StepEnded { id, .. } | Event::StepMovedToBackground { id }) => {
            approval.step == *id
        }
        Move::Send | Move::AnswerApproval(_) | Move::Apply(_) => stops_the_agent(last),
    }
}

fn run() -> Action {
    Action::Work(Work::Run("npm test".into()))
}

fn read() -> Action {
    Action::Look(Target::File("deliver.ts".into()))
}

fn started(id: &str, action: Action) -> Event {
    Event::StepStarted {
        id: id.into(),
        action,
    }
}

fn ended(id: &str) -> Event {
    Event::StepEnded {
        id: id.into(),
        result: StepResult::Done,
    }
}

fn turn_ended(started_by: StartedBy, outcome: Outcome) -> Event {
    Event::TurnEnded {
        started_by,
        outcome,
    }
}

fn requested(id: &str) -> Event {
    Event::ApprovalRequested(Approval {
        id: id.into(),
        step: STEP.into(),
        asked_by: AskedBy::Agent,
        reason: None,
        action: run(),
        change: None,
        settings: vec![],
        for_session: vec![],
    })
}
