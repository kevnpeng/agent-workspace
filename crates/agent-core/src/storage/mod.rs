mod database;
mod entries;
mod error;
mod leftover_agents;

pub use error::StorageError;
pub use leftover_agents::Opening;

use crate::git::Worktree;
use rusqlite::Connection;
use session_model::{Activity, Entry, SavedSession, Unsaved};
use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicI64, Ordering},
    },
    time::SystemTime,
};

const LONGEST_TITLE: usize = 200;

#[derive(Clone)]
pub struct Storage(Arc<Shared>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(i64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: SessionId,
    pub worktree: Worktree,
    pub title: Arc<str>,
    pub last_message: SystemTime,
    pub activity: Activity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub open_session: Option<SessionId>,
    pub sessions_are_hidden: bool,
}

struct Shared {
    connection: Mutex<Connection>,
    unwritten: Mutex<Unwritten>,
    last_id: AtomicI64,
}

#[derive(Default)]
struct Unwritten {
    waiting: Changes,
    layout: Option<Layout>,
    being_written: BTreeSet<SessionId>,
}

type Changes = BTreeMap<SessionId, ChangedSession>;

struct ChangedSession {
    worktree: Worktree,
    last_message: SystemTime,
    unsaved: Unsaved,
}

impl SessionSummary {
    pub fn title_for(first_message: &str) -> Arc<str> {
        let first_line = first_message.lines().next().unwrap_or_default();
        let title: String = first_line.chars().take(LONGEST_TITLE).collect();
        title.into()
    }
}

impl Storage {
    pub fn open(file: &Path) -> Result<Opening, StorageError> {
        Opening::start(file)
    }

    fn new(connection: Connection) -> Result<Self, StorageError> {
        let last_id = database::last_id(&connection)?;
        Ok(Self(Arc::new(Shared {
            connection: Mutex::new(connection),
            unwritten: Mutex::default(),
            last_id: AtomicI64::new(last_id),
        })))
    }

    pub fn new_session(&self) -> SessionId {
        SessionId(self.0.last_id.fetch_add(1, Ordering::Relaxed) + 1)
    }

    pub fn change_session(
        &self,
        id: SessionId,
        worktree: Worktree,
        last_message: SystemTime,
        unsaved: Unsaved,
    ) {
        let changed = ChangedSession {
            worktree,
            last_message,
            unsaved,
        };
        self.unwritten().change(id, changed);
    }

    pub fn change_layout(&self, layout: Layout) {
        self.unwritten().layout = Some(layout);
    }

    pub fn write(&self) -> Result<(), StorageError> {
        let mut connection = self.connection();
        let (changes, layout) = self.unwritten().start_writing();
        let written = database::write(&mut connection, &changes, layout);
        let mut unwritten = self.unwritten();
        unwritten.being_written.clear();
        if written.is_err() {
            unwritten.write_again(changes, layout);
        }
        written
    }

    pub fn has_written(&self, id: SessionId) -> bool {
        let unwritten = self.unwritten();
        !unwritten.waiting.contains_key(&id) && !unwritten.being_written.contains(&id)
    }

    pub fn sessions(&self) -> Result<Vec<SessionSummary>, StorageError> {
        database::sessions(&self.connection())
    }

    pub fn layout(&self) -> Result<Layout, StorageError> {
        database::layout(&self.connection())
    }

    pub fn load(&self, id: SessionId) -> Result<SavedSession, StorageError> {
        database::load(&self.connection(), id)
    }

    pub fn load_older(&self, id: SessionId, before: usize) -> Result<Vec<Entry>, StorageError> {
        entries::load_before(&self.connection(), id, before)
    }

    pub fn has_written_everything(&self) -> bool {
        let unwritten = self.unwritten();
        unwritten.waiting.is_empty() && unwritten.layout.is_none()
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.0.connection.lock().expect("no writer has panicked")
    }

    fn unwritten(&self) -> MutexGuard<'_, Unwritten> {
        self.0.unwritten.lock().expect("no writer has panicked")
    }
}

impl Unwritten {
    fn change(&mut self, id: SessionId, newer: ChangedSession) {
        match self.waiting.get_mut(&id) {
            Some(older) => {
                older.last_message = newer.last_message;
                older.unsaved.update(newer.unsaved);
            }
            None => {
                self.waiting.insert(id, newer);
            }
        }
    }

    fn start_writing(&mut self) -> (Changes, Option<Layout>) {
        self.being_written = self.waiting.keys().copied().collect();
        (mem::take(&mut self.waiting), self.layout.take())
    }

    fn write_again(&mut self, older: Changes, layout: Option<Layout>) {
        for (id, newer) in mem::replace(&mut self.waiting, older) {
            self.change(id, newer);
        }
        self.layout = self.layout.or(layout);
    }
}

#[cfg(test)]
mod tests;
