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
    step: Arc<str>,
    target: Target,
    state: StepState,
}

impl Look {
    pub(crate) fn start(&mut self, step: Arc<str>, target: Target) {
        self.tries.push(Try {
            step,
            target,
            state: StepState::Running,
        });
    }

    pub(crate) fn change(&mut self, step: &Arc<str>, state: StepState) {
        let latest = self.tries.iter_mut().rfind(|tried| tried.step == *step);
        if let Some(latest) = latest {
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
