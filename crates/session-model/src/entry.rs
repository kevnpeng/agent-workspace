use crate::{
    event::MemoryChange,
    step::{Step, StepResult, StepState, Target},
};
use std::sync::Arc;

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
        let changed = self.tries.iter_mut().find(|tried| tried.step == *step);
        if let Some(changed) = changed {
            changed.state = state;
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

    pub fn is_running(&self) -> bool {
        self.tries
            .iter()
            .any(|tried| tried.state == StepState::Running)
    }

    pub fn is_waiting(&self) -> bool {
        self.tries
            .iter()
            .any(|tried| tried.state == StepState::Waiting)
    }

    pub fn failed(&self) -> usize {
        self.targets_where_every_try(|state| match state {
            StepState::Ended(StepResult::Failed | StepResult::Denied | StepResult::Stopped) => true,
            StepState::Running
            | StepState::Waiting
            | StepState::Ended(StepResult::Done | StepResult::Changed(_)) => false,
        })
    }

    pub fn denied(&self) -> usize {
        self.targets_where_every_try(|state| *state == StepState::Ended(StepResult::Denied))
    }

    pub fn stopped(&self) -> usize {
        self.targets_where_every_try(|state| *state == StepState::Ended(StepResult::Stopped))
    }

    fn targets_where_every_try(&self, is_in: impl Fn(&StepState) -> bool) -> usize {
        let files = self.files().into_iter().cloned().map(Target::File);
        let patterns = self.patterns().into_iter().cloned().map(Target::Pattern);
        files
            .chain(patterns)
            .filter(|target| {
                self.tries
                    .iter()
                    .filter(|tried| tried.target == *target)
                    .all(|tried| is_in(&tried.state))
            })
            .count()
    }
}
