use crate::{
    event::MemoryChange,
    step::{Step, StepResult, Target},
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
    files: Vec<Arc<str>>,
    patterns: Vec<Arc<str>>,
    running: usize,
    failed: usize,
}

impl Look {
    pub(crate) fn start(&mut self, target: Target) {
        match target {
            Target::File(file) => {
                if !self.files.contains(&file) {
                    self.files.push(file);
                }
            }
            Target::Pattern(pattern) => self.patterns.push(pattern),
        }
        self.running += 1;
    }

    pub(crate) fn end(&mut self, result: &StepResult) {
        self.running -= 1;
        match result {
            StepResult::Done | StepResult::Changed(_) => {}
            StepResult::Failed | StepResult::Stopped => self.failed += 1,
        }
    }

    pub fn files(&self) -> &[Arc<str>] {
        &self.files
    }

    pub fn patterns(&self) -> &[Arc<str>] {
        &self.patterns
    }

    pub fn is_running(&self) -> bool {
        self.running > 0
    }

    pub fn failed(&self) -> usize {
        self.failed
    }
}
