use crate::theme::{self, Palette, TypographyExt};
use gpui_kit::{
    Div, IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled, base::TestTextExt, div, px,
};
use session_model::{
    ChangeKind, FileChange, Look, LookState, MemoryChange, Problem, Step, StepResult, StepState,
    Work,
};

const VERB_WIDTH: Pixels = px(84.);
const RESULT_UNKNOWN: &str = "result unknown";

enum Subject {
    Code(SharedString),
    Words(SharedString),
}

enum Remark {
    Nothing,
    Word(SharedString),
    Failed(SharedString),
    Lines { added: usize, removed: usize },
}

pub fn look(look: &Look, palette: Palette) -> Div {
    let (files, patterns) = (look.files(), look.patterns());
    let targets = files.len() + patterns.len();
    let state = look.state();
    let (verb, subject) = match (&files[..], &patterns[..]) {
        ([file], []) => (reading(state), code(file)),
        ([], [pattern]) => (searching(state, targets), code(pattern)),
        ([], patterns) => (searching(state, targets), words(times(patterns.len()))),
        (files, []) => (reading(state), words(count(files.len(), "file"))),
        (files, patterns) => (
            reading(state),
            words(format!(
                "{}, searched {}",
                count(files.len(), "file"),
                times(patterns.len())
            )),
        ),
    };
    let remark = match state {
        LookState::Running | LookState::Done => Remark::Nothing,
        LookState::Waiting => Remark::Word("waiting".into()),
        LookState::Unfinished {
            targets: unfinished,
            problem,
        } => {
            let word = match problem {
                Problem::Failed => "failed",
                Problem::Denied => "denied",
                Problem::Stopped => "stopped",
                Problem::Unknown => "unknown",
                Problem::Mixed => "unfinished",
            };
            let word = if targets > 1 {
                format!("{unfinished} {word}").into()
            } else if problem == Problem::Unknown {
                RESULT_UNKNOWN.into()
            } else {
                word.into()
            };
            match problem {
                Problem::Failed => Remark::Failed(word),
                Problem::Denied | Problem::Stopped | Problem::Unknown | Problem::Mixed => {
                    Remark::Word(word)
                }
            }
        }
    };
    line(verb, subject, remark, palette)
}

pub fn step(Step { work, state }: &Step, palette: Palette) -> Div {
    let Verbs {
        doing,
        did,
        tried,
        asked,
    } = verbs(work);
    let (verb, remark) = match state {
        StepState::Running => (doing, if_delegated(work, "running")),
        StepState::Waiting => (asked, Remark::Word("waiting".into())),
        StepState::Ended(StepResult::Done) => (did, if_delegated(work, "done")),
        StepState::Ended(StepResult::Changed(change)) => return changed(change, palette),
        StepState::Ended(StepResult::Denied) => (asked, Remark::Word("denied".into())),
        StepState::Ended(StepResult::Failed) => (tried, Remark::Failed("failed".into())),
        StepState::Ended(StepResult::Stopped) => (asked, Remark::Word("stopped".into())),
        StepState::Ended(StepResult::Unknown) => (asked, Remark::Word(RESULT_UNKNOWN.into())),
    };
    line(verb, subject(work), remark, palette)
}

fn if_delegated(work: &Work, word: &'static str) -> Remark {
    if matches!(work, Work::Delegate(_)) {
        Remark::Word(word.into())
    } else {
        Remark::Nothing
    }
}

pub fn memory_change(change: MemoryChange, agent_name: &str, palette: Palette) -> Div {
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
    line(verb, words(consequence), Remark::Nothing, palette)
}

pub fn labelled(label: &'static str, colour: Rgba) -> Div {
    beside_a(verb(label).text_color(colour))
}

pub fn failed(palette: Palette) -> Div {
    beside_a(
        verb("Failed")
            .typography(theme::UI_STRONG)
            .text_color(palette.failed),
    )
}

fn beside_a(verb: Div) -> Div {
    div().flex().gap_2().typography(theme::UI).child(verb)
}

fn verb(label: &'static str) -> Div {
    div()
        .flex_none()
        .w(VERB_WIDTH)
        .child(div().child(label).test_text(label))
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

fn changed(change: &FileChange, palette: Palette) -> Div {
    let verb = match change.kind {
        ChangeKind::Created => "Created",
        ChangeKind::Edited => "Edited",
    };
    let remark = Remark::Lines {
        added: change.added,
        removed: change.removed,
    };
    line(verb, code(&change.file), remark, palette)
}

fn line(verb: &'static str, subject: Subject, remark: Remark, palette: Palette) -> Div {
    let subject_area = div().flex_1().min_w_0().truncate();
    let line = labelled(verb, palette.on_surface_muted).child(match subject {
        Subject::Code(text) => subject_area
            .typography(theme::CODE)
            .child(text.clone())
            .test_text(text),
        Subject::Words(text) => subject_area.child(text.clone()).test_text(text),
    });
    match remark {
        Remark::Nothing => line,
        Remark::Word(word) => line.child(
            div()
                .flex_none()
                .text_color(palette.on_surface_muted)
                .child(word.clone())
                .test_text(word),
        ),
        Remark::Failed(word) => line.child(
            div()
                .flex_none()
                .typography(theme::UI_STRONG)
                .text_color(palette.failed)
                .child(word.clone())
                .test_text(word),
        ),
        Remark::Lines { added, removed } => line
            .children((added > 0).then(|| lines(format!("+{added}"), palette.added)))
            .children((removed > 0).then(|| lines(format!("−{removed}"), palette.removed))),
    }
}

fn lines(amount: String, colour: Rgba) -> impl IntoElement {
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

fn reading(state: LookState) -> &'static str {
    match state {
        LookState::Running => "Reading",
        LookState::Waiting | LookState::Done | LookState::Unfinished { .. } => "Read",
    }
}

fn searching(state: LookState, targets: usize) -> &'static str {
    match state {
        LookState::Running => "Searching",
        LookState::Waiting => "Search",
        LookState::Unfinished {
            targets: unfinished,
            ..
        } if unfinished == targets => "Search",
        LookState::Done | LookState::Unfinished { .. } => "Searched",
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
