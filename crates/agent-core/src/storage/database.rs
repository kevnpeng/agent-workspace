use super::{
    ChangedSession, Changes, LONGEST_TITLE, Layout, SessionId, SessionSummary, StorageError,
    entries,
};
use platform::folder;
use rusqlite::{Connection, Row, TransactionBehavior, params};
use session_model::{AgentProcess, Progress, SavedActivity, SavedSession};
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PATIENCE: Duration = Duration::from_millis(500);
const VERSIONS: [&str; 3] = [FIRST_TABLES, AGENT_PROCESSES, SEVERAL_SESSIONS];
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
ALTER TABLE session RENAME COLUMN in_a_turn TO is_working;
ALTER TABLE session ADD COLUMN process_id INTEGER;
ALTER TABLE session ADD COLUMN process_started_at INTEGER;
";
const SEVERAL_SESSIONS: &str = "
ALTER TABLE session ADD COLUMN last_message INTEGER NOT NULL DEFAULT 0;
ALTER TABLE session ADD COLUMN activity TEXT NOT NULL DEFAULT 'quiet';
UPDATE session SET last_message = 1000 * unixepoch() + id,
                   activity = iif(is_working, 'working', 'quiet');
ALTER TABLE session DROP COLUMN is_working;

CREATE TABLE layout (
    only_row INTEGER PRIMARY KEY CHECK (only_row = 1),
    open_session INTEGER REFERENCES session,
    sessions_are_hidden INTEGER NOT NULL
) STRICT;
INSERT INTO layout SELECT 1, max(id), 0 FROM session;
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

pub fn last_id(connection: &Connection) -> Result<i64, StorageError> {
    Ok(
        connection.query_row("SELECT coalesce(max(id), 0) FROM session", [], |row| {
            row.get(0)
        })?,
    )
}

pub fn layout(connection: &Connection) -> Result<Layout, StorageError> {
    let layout = connection.query_row(
        "SELECT open_session, sessions_are_hidden FROM layout",
        [],
        |row| {
            Ok(Layout {
                open_session: row.get::<_, Option<i64>>(0)?.map(SessionId),
                sessions_are_hidden: row.get(1)?,
            })
        },
    )?;
    Ok(layout)
}

pub fn sessions(connection: &Connection) -> Result<Vec<SessionSummary>, StorageError> {
    let mut select = connection.prepare(
        "SELECT id, folder, coalesce(substr(text, 1, ?1), '') AS first_message,
                last_message, activity
         FROM session LEFT JOIN entry ON entry.session = id AND position = 0",
    )?;
    let sessions = select.query_and_then([LONGEST_TITLE], |row| {
        let first_message: String = row.get("first_message")?;
        Ok(SessionSummary {
            id: SessionId(row.get("id")?),
            folder: folder::from_bytes(row.get("folder")?).into(),
            title: SessionSummary::title_for(&first_message),
            last_message: UNIX_EPOCH + Duration::from_millis(row.get("last_message")?),
            activity: activity(row)?.once_reopened(),
        })
    })?;
    sessions.collect()
}

pub fn load(connection: &Connection, id: SessionId) -> Result<SavedSession, StorageError> {
    let progress = connection.query_row_and_then(
        "SELECT resume_from, activity, process_id, process_started_at
         FROM session WHERE id = ?1",
        [id.0],
        |row| -> Result<_, StorageError> {
            Ok(Progress {
                resume_from: row.get("resume_from")?,
                activity: activity(row)?,
                agent: Option::zip(row.get("process_id")?, row.get("process_started_at")?)
                    .map(|(id, started_at)| AgentProcess { id, started_at }),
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

pub fn write(
    connection: &mut Connection,
    changes: &Changes,
    layout: Option<Layout>,
) -> Result<(), StorageError> {
    if changes.is_empty() && layout.is_none() {
        return Ok(());
    }
    let transaction = connection.transaction()?;
    for (id, session) in changes {
        save_session(&transaction, *id, session)?;
    }
    if let Some(layout) = layout {
        transaction.execute(
            "UPDATE layout SET open_session = ?1, sessions_are_hidden = ?2",
            params![
                layout.open_session.map(|id| id.0),
                layout.sessions_are_hidden
            ],
        )?;
    }
    Ok(transaction.commit()?)
}

fn save_session(
    connection: &Connection,
    id: SessionId,
    ChangedSession {
        folder,
        last_message,
        unsaved,
    }: &ChangedSession,
) -> Result<(), StorageError> {
    let progress = &unsaved.progress;
    connection
        .prepare_cached(
            "INSERT INTO session (id, folder, resume_from, activity,
                                  process_id, process_started_at, last_message)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (id) DO UPDATE SET resume_from = ?3, activity = ?4,
                                            process_id = ?5, process_started_at = ?6,
                                            last_message = ?7",
        )?
        .execute(params![
            id.0,
            folder::to_bytes(folder),
            progress.resume_from,
            activity_column(progress.activity),
            progress.agent.map(|agent| agent.id),
            progress.agent.map(|agent| agent.started_at),
            milliseconds(*last_message),
        ])?;
    for (position, entry) in &unsaved.entries {
        entries::save(connection, id, *position, entry)?;
    }
    Ok(())
}

fn activity(row: &Row<'_>) -> Result<SavedActivity, StorageError> {
    match row.get_ref("activity")?.as_str().unwrap_or_default() {
        "working" => Ok(SavedActivity::Working),
        "needs review" => Ok(SavedActivity::NeedsReview),
        "quiet" => Ok(SavedActivity::Quiet),
        _ => Err(StorageError::Damaged("a session has no known activity")),
    }
}

fn activity_column(activity: SavedActivity) -> &'static str {
    match activity {
        SavedActivity::Working => "working",
        SavedActivity::NeedsReview => "needs review",
        SavedActivity::Quiet => "quiet",
    }
}

fn milliseconds(time: SystemTime) -> i64 {
    let since_1970 = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since_1970.as_millis()).unwrap_or(i64::MAX)
}
