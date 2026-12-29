use crate::{activity::SavedActivity, entry::Entry};
use alloc::{collections::BTreeMap, sync::Arc, vec::Vec};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub resume_from: Option<Arc<str>>,
    pub activity: SavedActivity,
    pub agent: Option<AgentProcess>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentProcess {
    pub id: u32,
    pub started_at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedSession {
    pub progress: Progress,
    pub requests: usize,
    pub first_loaded: usize,
    pub latest: Vec<Entry>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unsaved {
    pub progress: Progress,
    pub entries: BTreeMap<usize, Entry>,
}

impl SavedSession {
    pub(crate) fn never_delivered(&self) -> Option<&Arc<str>> {
        if self.progress.agent.is_some() {
            return None;
        }
        self.latest.iter().rev().find_map(|entry| match entry {
            Entry::Request { text, .. } => Some(text),
            Entry::Writing(_)
            | Entry::Reply(_)
            | Entry::Look(_)
            | Entry::Step(_)
            | Entry::MemoryChange(_)
            | Entry::Stopped
            | Entry::CutOff
            | Entry::Blocked(_)
            | Entry::Failure(_) => None,
        })
    }
}

impl Unsaved {
    pub fn update(&mut self, newer: Self) {
        self.progress = newer.progress;
        self.entries.extend(newer.entries);
    }
}
