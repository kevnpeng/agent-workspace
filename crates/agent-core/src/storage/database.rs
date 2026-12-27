use super::{
    ChangedSession, Changes, LastSession, SessionId, StorageError, entries, leftover_agents,
};
use platform::folder;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use session_model::{Progress, SavedSession};
use std::{fs, path::Path, time::Duration};

const PATIENCE: Duration = Duration::from_millis(500);
const VERSIONS: [&str; 2] = [FIRST_TABLES, AGENT_PROCESSES];
pub const FIRST_TABLES: &str = "
CREATE TABLE session (
    id INTEGER PRIMARY KEY,
    folder BLOB NOT NULL,
    resume_from TEXT,
    in_a_turn INTEGER NOT NULL
) STRICT;

CREATE TABLE entry (
    session INTEGER NOT NULL REFERENCES session ON DELETE CASCADE,
    position INTEGER NOT NULL,
    kind TEXT NOT NULL,
    text TEXT,
    request_number INTEGER,
    result TEXT,
    changed_file TEXT,
    lines_added INTEGER,
    lines_removed INTEGER,
    PRIMARY KEY (session, position)
) STRICT;

CREATE TABLE looked_at (
    session INTEGER NOT NULL,
    position INTEGER NOT NULL,
    place INTEGER NOT NULL,
    kind TEXT NOT NULL,
    text TEXT NOT NULL,
    result TEXT NOT NULL,
    PRIMARY KEY (session, position, place),
    FOREIGN KEY (session, position) REFERENCES entry ON DELETE CASCADE
) STRICT;
";
const AGENT_PROCESSES: &str = "
ALTER TABLE session ADD COLUMN process_id INTEGER;
ALTER TABLE session ADD COLUMN process_started_at INTEGER;
";

pub fn open(file: &Path) -> Result<Connection, StorageError> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(StorageError::Folder)?;
    }
    let mut connection = Connection::open(file)?;
    connection.busy_timeout(PATIENCE)?;
    connection.pragma_update(None, "locking_mode", "exclusive")?;
    connection.pragma_update(None, "journal_mode", "wal")?;
    connection.pragma_update(None, "synchronous", "normal")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Exclusive)?;
    let version: usize = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let missing = VERSIONS
        .get(version..)
        .ok_or(StorageError::FromANewerVersion)?;
    for changes in missing {
        transaction.execute_batch(changes)?;
    }
    transaction.pragma_update(None, "user_version", VERSIONS.len())?;
    transaction.commit()?;
    Ok(connection)
}

pub fn last_session(connection: &Connection) -> Result<Option<LastSession>, StorageError> {
    let last = connection
        .query_row(
            "SELECT id, folder FROM session ORDER BY id DESC LIMIT 1",
            [],
            |row| {
                Ok(LastSession {
                    id: SessionId(row.get(0)?),
                    folder: folder::from_bytes(row.get(1)?),
                })
            },
        )
        .optional()?;
    Ok(last)
}

pub fn load(connection: &Connection, id: SessionId) -> Result<SavedSession, StorageError> {
    let progress = connection.query_row(
        "SELECT resume_from, in_a_turn, process_id, process_started_at
         FROM session WHERE id = ?1",
        [id.0],
        |row| {
            Ok(Progress {
                resume_from: row.get(0)?,
                in_a_turn: row.get(1)?,
                agent: leftover_agents::process(row)?,
            })
        },
    )?;
    let end = entries::end(connection, id)?;
    let latest = entries::load_before(connection, id, end)?;
    Ok(SavedSession {
        progress,
        requests: entries::last_request(connection, id)?,
        first_loaded: end - latest.len(),
        latest,
    })
}

pub fn write(connection: &mut Connection, changes: &Changes) -> Result<(), StorageError> {
    if changes.is_empty() {
        return Ok(());
    }
    let transaction = connection.transaction()?;
    for (id, session) in changes {
        save_session(&transaction, *id, session)?;
    }
    Ok(transaction.commit()?)
}

fn save_session(
    connection: &Connection,
    id: SessionId,
    ChangedSession { folder, unsaved }: &ChangedSession,
) -> Result<(), StorageError> {
    connection
        .prepare_cached(
            "INSERT INTO session (id, folder, resume_from, in_a_turn,
                                  process_id, process_started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET resume_from = ?3, in_a_turn = ?4,
                                            process_id = ?5, process_started_at = ?6",
        )?
        .execute(params![
            id.0,
            folder::to_bytes(folder),
            unsaved.progress.resume_from,
            unsaved.progress.in_a_turn,
            unsaved.progress.agent.map(|agent| agent.id),
            unsaved.progress.agent.map(|agent| agent.started_at),
        ])?;
    for (position, entry) in &unsaved.entries {
        entries::save(connection, id, *position, entry)?;
    }
    Ok(())
}
