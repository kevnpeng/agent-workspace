mod database;
mod entries;
mod error;
mod leftover_agents;

pub use error::StorageError;
pub use leftover_agents::Opening;

use rusqlite::Connection;
use session_model::{Entry, SavedSession, Unsaved};
use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicI64, Ordering},
    },
};

#[derive(Clone)]
pub struct Storage(Arc<Shared>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(i64);

#[derive(Debug, PartialEq, Eq)]
pub struct LastSession {
    pub id: SessionId,
    pub folder: PathBuf,
}

struct Shared {
    connection: Mutex<Connection>,
    unwritten: Mutex<Unwritten>,
    last_id: AtomicI64,
}

#[derive(Default)]
struct Unwritten {
    waiting: Changes,
    being_written: BTreeSet<SessionId>,
}

type Changes = BTreeMap<SessionId, ChangedSession>;

struct ChangedSession {
    folder: PathBuf,
    unsaved: Unsaved,
}

impl Storage {
    pub fn open(file: &Path) -> Result<Opening, StorageError> {
        Opening::start(file)
    }

    fn new(connection: Connection) -> Result<Self, StorageError> {
        let last_id = database::last_session(&connection)?.map_or(0, |last| last.id.0);
        Ok(Self(Arc::new(Shared {
            connection: Mutex::new(connection),
            unwritten: Mutex::default(),
            last_id: AtomicI64::new(last_id),
        })))
    }

    pub fn new_session(&self) -> SessionId {
        SessionId(self.0.last_id.fetch_add(1, Ordering::Relaxed) + 1)
    }

    pub fn change_session(&self, id: SessionId, folder: &Path, unsaved: Unsaved) {
        self.unwritten()
            .waiting
            .entry(id)
            .or_insert_with(|| ChangedSession {
                folder: folder.to_owned(),
                unsaved: Unsaved::default(),
            })
            .unsaved
            .update(unsaved);
    }

    pub fn write(&self) -> Result<(), StorageError> {
        let mut connection = self.connection();
        let changes = self.unwritten().start_writing();
        let written = database::write(&mut connection, &changes);
        let mut unwritten = self.unwritten();
        unwritten.being_written.clear();
        if written.is_err() {
            unwritten.write_again(changes);
        }
        written
    }

    pub fn has_written(&self, id: SessionId) -> bool {
        let unwritten = self.unwritten();
        !unwritten.waiting.contains_key(&id) && !unwritten.being_written.contains(&id)
    }

    pub fn last_session(&self) -> Result<Option<LastSession>, StorageError> {
        database::last_session(&self.connection())
    }

    pub fn load(&self, id: SessionId) -> Result<SavedSession, StorageError> {
        database::load(&self.connection(), id)
    }

    pub fn load_older(&self, id: SessionId, before: usize) -> Result<Vec<Entry>, StorageError> {
        entries::load_before(&self.connection(), id, before)
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.0.connection.lock().expect("no writer has panicked")
    }

    fn unwritten(&self) -> MutexGuard<'_, Unwritten> {
        self.0.unwritten.lock().expect("no writer has panicked")
    }
}

impl Unwritten {
    fn start_writing(&mut self) -> Changes {
        self.being_written = self.waiting.keys().copied().collect();
        mem::take(&mut self.waiting)
    }

    fn write_again(&mut self, older: Changes) {
        for (id, newer) in mem::replace(&mut self.waiting, older) {
            match self.waiting.get_mut(&id) {
                Some(older) => older.unsaved.update(newer.unsaved),
                None => {
                    self.waiting.insert(id, newer);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
