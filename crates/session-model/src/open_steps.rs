use crate::step::StepResult;
use alloc::{sync::Arc, vec::Vec};

#[derive(Debug, Default)]
pub struct OpenSteps {
    open: Vec<OpenStep>,
    missed: Vec<OpenStep>,
}

#[derive(Debug)]
struct OpenStep {
    id: Arc<str>,
    entry: usize,
    ends: Ends,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    WithinTheTurn,
    InTheBackground,
}

impl OpenSteps {
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    pub fn entry(&self, id: &str) -> Option<usize> {
        let step = self.open.iter().find(|step| *step.id == *id)?;
        Some(step.entry)
    }

    pub fn first_entry(&self) -> Option<usize> {
        self.open.iter().map(|step| step.entry).min()
    }

    pub fn ids(&self) -> Vec<Arc<str>> {
        self.open.iter().map(|step| step.id.clone()).collect()
    }

    pub fn ids_within_the_turn(&self) -> Vec<Arc<str>> {
        self.open
            .iter()
            .filter(|step| step.ends == Ends::WithinTheTurn)
            .map(|step| step.id.clone())
            .collect()
    }

    pub fn start(&mut self, id: Arc<str>, entry: usize) {
        self.open.push(OpenStep {
            id,
            entry,
            ends: Ends::WithinTheTurn,
        });
    }

    pub fn move_to_background(&mut self, id: &str) {
        if let Some(step) = self.open.iter_mut().find(|step| *step.id == *id) {
            step.ends = Ends::InTheBackground;
        }
    }

    pub fn end(&mut self, id: &str, result: &StepResult) -> Option<usize> {
        let step = take(&mut self.open, id).or_else(|| take(&mut self.missed, id))?;
        let entry = step.entry;
        if *result == StepResult::Unknown {
            self.missed.push(step);
        }
        Some(entry)
    }

    pub fn forget_missed_before(&mut self, entry: usize) {
        self.missed.retain(|step| step.entry >= entry);
    }
}

fn take(steps: &mut Vec<OpenStep>, id: &str) -> Option<OpenStep> {
    let position = steps.iter().position(|step| *step.id == *id)?;
    Some(steps.remove(position))
}
