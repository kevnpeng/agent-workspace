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

    pub(crate) fn end(&mut self, step: &Arc<str>, result: StepResult) {
        let ended = self
            .tries
            .iter_mut()
            .find(|tried| tried.step == *step && tried.state == StepState::Running);
        if let Some(ended) = ended {
            ended.state = StepState::Ended(result);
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

    pub fn failed(&self) -> usize {
        let files = self.files().into_iter().cloned().map(Target::File);
        let patterns = self.patterns().into_iter().cloned().map(Target::Pattern);
        files
            .chain(patterns)
            .filter(|target| self.every_try_failed(target))
            .count()
    }

    fn every_try_failed(&self, target: &Target) -> bool {
        self.tries
            .iter()
            .filter(|tried| tried.target == *target)
            .all(|tried| match tried.state {
                StepState::Ended(StepResult::Failed | StepResult::Stopped) => true,
                StepState::Running
                | StepState::Ended(StepResult::Done | StepResult::Changed(_)) => false,
            })
    }
}
