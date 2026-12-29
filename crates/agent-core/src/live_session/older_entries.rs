use super::LiveSession;
use crate::{Notice, storage::StorageError};
use session_model::Entry;

const KEPT_IN_MEMORY: usize = 200;
const MOST_IN_MEMORY: usize = 400;

pub(super) enum OlderEntries {
    NotLoading,
    Loading,
    Unreadable(Notice),
}

impl LiveSession {
    pub fn load_older(
        &mut self,
    ) -> Option<impl FnOnce() -> Result<Vec<Entry>, StorageError> + Send + use<>> {
        let (id, first_loaded) = (self.id, self.state.first_loaded());
        if first_loaded == 0 || !matches!(self.older, OlderEntries::NotLoading) {
            return None;
        }
        self.older = OlderEntries::Loading;
        let storage = self.storage.clone();
        Some(move || storage.load_older(id, first_loaded))
    }

    pub fn add_older(&mut self, loaded: Result<Vec<Entry>, StorageError>) -> usize {
        match loaded {
            Ok(entries) => {
                self.older = OlderEntries::NotLoading;
                let added = entries.len();
                self.state.add_older(entries);
                added
            }
            Err(error) => {
                self.older = OlderEntries::Unreadable(Notice {
                    headline: "Earlier messages can't be shown".into(),
                    details: vec![format!("Marimba couldn't load them: {error}.").into()],
                });
                0
            }
        }
    }

    pub fn why_older_is_missing(&self) -> Option<&Notice> {
        match &self.older {
            OlderEntries::Unreadable(notice) => Some(notice),
            OlderEntries::NotLoading | OlderEntries::Loading => None,
        }
    }

    pub fn forget_old_entries(&mut self) -> usize {
        if matches!(self.older, OlderEntries::NotLoading)
            && self.state.entries().len() > MOST_IN_MEMORY
            && self.storage.has_written(self.id)
        {
            self.state.forget_all_but(KEPT_IN_MEMORY)
        } else {
            0
        }
    }
}
