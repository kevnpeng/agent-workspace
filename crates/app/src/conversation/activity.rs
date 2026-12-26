use crate::theme::{self, TypographyExt};
use gpui_kit::{Div, ParentElement, Pixels, SharedString, Styled, base::TestTextExt, div, px};
use session_model::{
    ChangeKind, FileChange, Look, MemoryChange, Step, StepResult, StepState, Work,
};

const VERB_WIDTH: Pixels = px(74.);

enum Subject {
    Code(SharedString),
    Words(SharedString),
}

enum Outcome {
    Unremarkable,
    Word(SharedString),
    Lines { added: usize, removed: usize },
}

pub fn look(look: &Look) -> Div {
    let (verb, subject) = match (&look.files()[..], &look.patterns()[..]) {
        ([file], []) => (reading(look), code(file)),
        ([], [pattern]) => (searching(look), code(pattern)),
        ([], patterns) => (searching(look), words(times(patterns.len()))),
        (files, []) => (reading(look), words(count(files.len(), "file"))),
        (files, patterns) => (
            reading(look),
            words(format!(
                "{}, searched {}",
                count(files.len(), "file"),
                times(patterns.len())
            )),
        ),
    };
    line(verb, subject, look_outcome(look))
}

fn look_outcome(look: &Look) -> Outcome {
    if look.is_waiting() {
        return Outcome::Word("waiting".into());
    }
    let failed = look.failed();
    let problem = if look.denied() == failed {
        "denied"
    } else if look.stopped() == failed {
        "stopped"
    } else {
        "failed"
    };
    match (failed, look.files().len() + look.patterns().len()) {
        (0, _) => Outcome::Unremarkable,
        (_, 1) => Outcome::Word(problem.into()),
        (failed, _) => Outcome::Word(format!("{failed} {problem}").into()),
    }
}

pub fn step(Step { work, state }: &Step) -> Div {
    let Verbs {
        doing,
        did,
        tried,
        asked,
    } = verbs(work);
    let (verb, outcome) = match state {
        StepState::Running => (doing, if_delegated(work, "running")),
        StepState::Waiting => (asked, Outcome::Word("waiting".into())),
        StepState::Ended(StepResult::Done) => (did, if_delegated(work, "done")),
        StepState::Ended(StepResult::Changed(change)) => return changed(change),
        StepState::Ended(StepResult::Denied) => (asked, Outcome::Word("denied".into())),
        StepState::Ended(StepResult::Failed) => (tried, Outcome::Word("failed".into())),
        StepState::Ended(StepResult::Stopped) => (asked, Outcome::Word("stopped".into())),
    };
    line(verb, subject(work), outcome)
}

fn if_delegated(work: &Work, word: &'static str) -> Outcome {
    if matches!(work, Work::Delegate(_)) {
        Outcome::Word(word.into())
    } else {
        Outcome::Unremarkable
    }
}

pub fn memory_change(change: MemoryChange, agent_name: &str) -> Div {
    let (verb, consequence) = match change {
        MemoryChange::Cleared => (
            "Cleared",
            format!("{agent_name} doesn't remember anything above this line"),
        ),
        MemoryChange::Compacted => (
            "Compacted",
            format!("{agent_name} now works from a summary of what's above this line"),
        ),
    };
    line(verb, words(consequence), Outcome::Unremarkable)
}

pub fn labelled(label: &'static str) -> Div {
    div().flex().typography(theme::UI).child(
        div()
            .flex_none()
            .w(VERB_WIDTH)
            .text_color(theme::ON_SURFACE_MUTED)
            .child(div().child(label).test_text(label)),
    )
}

struct Verbs {
    doing: &'static str,
    did: &'static str,
    tried: &'static str,
    asked: &'static str,
}

fn verbs(work: &Work) -> Verbs {
    let (doing, did, tried, asked) = match work {
        Work::Edit(_) => ("Editing", "Edited", "Edit", "Edit"),
        Work::Write(_) => ("Writing", "Wrote", "Write", "Write"),
        Work::Run(_) => ("Running", "Ran", "Ran", "Run"),
        Work::Delegate(_) => ("Subagent", "Subagent", "Subagent", "Subagent"),
        Work::Fetch(_) => ("Fetching", "Fetched", "Fetch", "Fetch"),
        Work::UseTool(_) => ("Using", "Used", "Use", "Use"),
    };
    Verbs {
        doing,
        did,
        tried,
        asked,
    }
}

fn subject(work: &Work) -> Subject {
    match work {
        Work::Edit(file) | Work::Write(file) => code(file),
        Work::Run(command) => code(command),
        Work::Delegate(task) => words(task.to_string()),
        Work::Fetch(address) => code(address),
        Work::UseTool(tool) => code(tool),
    }
}

fn changed(change: &FileChange) -> Div {
    let verb = match change.kind {
        ChangeKind::Created => "Created",
        ChangeKind::Edited => "Edited",
    };
    let outcome = Outcome::Lines {
        added: change.added,
        removed: change.removed,
    };
    line(verb, code(&change.file), outcome)
}

fn line(verb: &'static str, subject: Subject, outcome: Outcome) -> Div {
    let subject_area = div().flex_1().min_w_0().truncate();
    let line = labelled(verb).gap_2().child(match subject {
        Subject::Code(text) => subject_area
            .typography(theme::CODE)
            .child(text.clone())
            .test_text(text),
        Subject::Words(text) => subject_area.child(text.clone()).test_text(text),
    });
    match outcome {
        Outcome::Unremarkable => line,
        Outcome::Word(word) => line.child(
            div()
                .flex_none()
                .text_color(theme::ON_SURFACE_MUTED)
                .child(word.clone())
                .test_text(word),
        ),
        Outcome::Lines { added, removed } => line
            .children((added > 0).then(|| lines(format!("+{added}"), theme::ADDED)))
            .children((removed > 0).then(|| lines(format!("−{removed}"), theme::REMOVED))),
    }
}

fn lines(amount: String, colour: gpui_kit::Rgba) -> impl gpui_kit::IntoElement {
    div()
        .flex_none()
        .typography(theme::CODE)
        .text_color(colour)
        .child(amount.clone())
        .test_text(amount)
}

fn code(text: &str) -> Subject {
    let mut lines = text.trim().lines();
    let first = lines.next().unwrap_or_default();
    Subject::Code(match lines.next() {
        Some(_) => format!("{first} …").into(),
        None => first.to_owned().into(),
    })
}

fn words(text: String) -> Subject {
    Subject::Words(text.into())
}

fn reading(look: &Look) -> &'static str {
    if look.is_running() { "Reading" } else { "Read" }
}

fn searching(look: &Look) -> &'static str {
    if look.is_running() {
        "Searching"
    } else {
        "Searched"
    }
}

fn count(amount: usize, thing: &str) -> String {
    if amount == 1 {
        format!("1 {thing}")
    } else {
        format!("{amount} {thing}s")
    }
}

fn times(amount: usize) -> String {
    match amount {
        1 => "once".into(),
        2 => "twice".into(),
        _ => format!("{amount} times"),
    }
}
