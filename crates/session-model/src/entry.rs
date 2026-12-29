use crate::{
    event::MemoryChange,
    step::{Step, StepResult, StepState, Target},
};
use alloc::{string::String, sync::Arc, vec::Vec};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Request { number: usize, text: Arc<str> },
    Writing(String),
    Reply(Arc<str>),
    Look(Look),
    Step(Step),
    MemoryChange(MemoryChange),
    Stopped,
    CutOff,
    Blocked(Option<Arc<str>>),
    Failure(Arc<str>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    tries: Vec<Try>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookState {
    Running,
    Waiting,
    Done,
    Unfinished { targets: usize, problem: Problem },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Failed,
    Denied,
    Stopped,
    Unknown,
    Mixed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Try {
    step: Option<Arc<str>>,
    target: Target,
    state: StepState,
}

impl Entry {
    pub(crate) fn change_step(&mut self, id: &Arc<str>, state: StepState) {
        match self {
            Self::Look(look) => look.change(id, state),
            Self::Step(step) => step.state = state,
            Self::Request { .. }
            | Self::Writing(_)
            | Self::Reply(_)
            | Self::MemoryChange(_)
            | Self::Stopped
            | Self::CutOff
            | Self::Blocked(_)
            | Self::Failure(_) => unreachable!("only a step or a look is recorded as running"),
        }
    }
}

impl Look {
    pub fn restore(tries: impl IntoIterator<Item = (Target, StepResult)>) -> Self {
        let tries = tries.into_iter().map(|(target, result)| Try {
            step: None,
            target,
            state: StepState::Ended(result),
        });
        Self {
            tries: tries.collect(),
        }
    }

    pub fn tries(&self) -> impl Iterator<Item = (&Target, &StepState)> {
        self.tries.iter().map(|tried| (&tried.target, &tried.state))
    }

    pub(crate) fn start(&mut self, step: Arc<str>, target: Target) {
        self.tries.push(Try {
            step: Some(step),
            target,
            state: StepState::Running,
        });
    }

    fn change(&mut self, step: &Arc<str>, state: StepState) {
        let mut latest_first = self.tries.iter_mut().rev();
        if let Some(latest) = latest_first.find(|tried| tried.step.as_ref() == Some(step)) {
            latest.state = state;
        }
    }

    pub fn files(&self) -> Vec<&Arc<str>> {
        let mut files = Vec::new();
        for tried in &self.tries {
            if let Target::File(file) = &tried.target
                && !files.contains(&file)
            {
                files.push(file);
            }
        }
        files
    }

    pub fn patterns(&self) -> Vec<&Arc<str>> {
        self.tries
            .iter()
            .filter_map(|tried| match &tried.target {
                Target::Pattern(pattern) => Some(pattern),
                Target::File(_) => None,
            })
            .collect()
    }

    pub fn state(&self) -> LookState {
        let is_any = |state| self.tries.iter().any(|tried| tried.state == state);
        if is_any(StepState::Waiting) {
            return LookState::Waiting;
        }
        if is_any(StepState::Running) {
            return LookState::Running;
        }
        let files = self.files().into_iter().cloned().map(Target::File);
        let patterns = self.patterns().into_iter().cloned().map(Target::Pattern);
        let problems: Vec<_> = files
            .chain(patterns)
            .filter_map(|target| self.problem(&target))
            .collect();
        match problems.first() {
            None => LookState::Done,
            Some(first) => LookState::Unfinished {
                targets: problems.len(),
                problem: if problems.iter().all(|problem| problem == first) {
                    *first
                } else {
                    Problem::Mixed
                },
            },
        }
    }

    fn problem(&self, target: &Target) -> Option<Problem> {
        let mut last = None;
        for tried in self.tries.iter().filter(|tried| tried.target == *target) {
            last = Some(match tried.state {
                StepState::Ended(StepResult::Failed) => Problem::Failed,
                StepState::Ended(StepResult::Denied) => Problem::Denied,
                StepState::Ended(StepResult::Stopped) => Problem::Stopped,
                StepState::Ended(StepResult::Unknown) => Problem::Unknown,
                StepState::Running
                | StepState::Waiting
                | StepState::Ended(StepResult::Done | StepResult::Changed(_)) => return None,
            });
        }
        last
    }
}
