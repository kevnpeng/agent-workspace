use super::{SessionId, StorageError};
use rusqlite::{Connection, OptionalExtension, Row, params};
use session_model::{
    ChangeKind, Entry, FileChange, Look, MemoryChange, Step, StepResult, StepState, Target, Work,
};
use std::sync::Arc;

pub const FAILURE: &str = "failure";
const LOADED_AT_ONCE: usize = 100;

#[derive(Default)]
struct Columns<'a> {
    kind: &'static str,
    text: Option<&'a str>,
    request_number: Option<usize>,
    result: Option<&'static str>,
    changed: Option<&'a FileChange>,
}

pub fn save(
    connection: &Connection,
    session: SessionId,
    position: usize,
    entry: &Entry,
) -> Result<(), StorageError> {
    connection
        .prepare_cached("DELETE FROM entry WHERE session = ?1 AND position = ?2")?
        .execute(params![session.0, position])?;
    let columns = columns(entry);
    connection
        .prepare_cached(
            "INSERT INTO entry (session, position, kind, text, request_number, result,
                                changed_file, lines_added, lines_removed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            session.0,
            position,
            columns.kind,
            columns.text,
            columns.request_number,
            columns.result,
            columns.changed.map(|change| &change.file),
            columns.changed.map(|change| change.added),
            columns.changed.map(|change| change.removed),
        ])?;
    if let Entry::Look(look) = entry {
        let mut insert = connection.prepare_cached(
            "INSERT INTO looked_at (session, position, place, kind, text, result)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (place, (target, state)) in look.tries().enumerate() {
            let (kind, text) = match target {
                Target::File(file) => ("file", file),
                Target::Pattern(pattern) => ("pattern", pattern),
            };
            let result = match state {
                StepState::Ended(StepResult::Changed(_)) => "done",
                StepState::Running | StepState::Waiting | StepState::Ended(_) => {
                    result_if_cut_off(state)
                }
            };
            insert.execute(params![session.0, position, place, kind, text, result])?;
        }
    }
    Ok(())
}

pub fn end(connection: &Connection, session: SessionId) -> Result<usize, StorageError> {
    let last: Option<usize> = connection.query_row(
        "SELECT max(position) FROM entry WHERE session = ?1",
        [session.0],
        |row| row.get(0),
    )?;
    Ok(last.map_or(0, |last| last + 1))
}

pub fn last_request(connection: &Connection, session: SessionId) -> Result<usize, StorageError> {
    let number = connection
        .query_row(
            "SELECT request_number FROM entry WHERE session = ?1 AND kind = 'request'
             ORDER BY position DESC LIMIT 1",
            [session.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(number.unwrap_or(0))
}

pub fn load_before(
    connection: &Connection,
    session: SessionId,
    before: usize,
) -> Result<Vec<Entry>, StorageError> {
    let first = before.saturating_sub(LOADED_AT_ONCE);
    let mut select = connection.prepare_cached(
        "SELECT position, kind, text, request_number, result,
                changed_file, lines_added, lines_removed
         FROM entry WHERE session = ?1 AND position >= ?2 AND position < ?3
         ORDER BY position",
    )?;
    let mut rows = select.query(params![session.0, first, before])?;
    let mut entries = Vec::with_capacity(before - first);
    while let Some(row) = rows.next()? {
        entries.push(entry(connection, session, row)?);
    }
    if entries.len() == before - first {
        Ok(entries)
    } else {
        Err(StorageError::Damaged("an entry is missing"))
    }
}

fn columns(entry: &Entry) -> Columns<'_> {
    let written = |kind, text| Columns {
        kind,
        text: Some(text),
        ..Columns::default()
    };
    let marked = |kind| Columns {
        kind,
        ..Columns::default()
    };
    match entry {
        Entry::Request { number, text } => Columns {
            request_number: Some(*number),
            ..written("request", text)
        },
        Entry::Writing(text) => written("reply", text),
        Entry::Reply(text) => written("reply", text),
        Entry::Blocked(reason) => Columns {
            kind: "blocked",
            text: reason.as_deref(),
            ..Columns::default()
        },
        Entry::Failure(text) => written(FAILURE, text),
        Entry::Stopped => marked("stopped"),
        Entry::CutOff => marked("cut off"),
        Entry::MemoryChange(MemoryChange::Cleared) => marked("memory cleared"),
        Entry::MemoryChange(MemoryChange::Compacted) => marked("memory compacted"),
        Entry::Look(_) => marked("look"),
        Entry::Step(Step { work, state }) => {
            let (kind, text) = match work {
                Work::Edit(file) => ("edit", file),
                Work::Write(file) => ("write", file),
                Work::Run(command) => ("run", command),
                Work::Delegate(task) => ("delegate", task),
                Work::Fetch(address) => ("fetch", address),
                Work::UseTool(tool) => ("use tool", tool),
            };
            Columns {
                result: Some(result_if_cut_off(state)),
                changed: match state {
                    StepState::Ended(StepResult::Changed(change)) => Some(change),
                    StepState::Running | StepState::Waiting | StepState::Ended(_) => None,
                },
                ..written(kind, text)
            }
        }
    }
}

fn result_if_cut_off(state: &StepState) -> &'static str {
    match state {
        StepState::Ended(StepResult::Done) => "done",
        StepState::Ended(StepResult::Changed(FileChange { kind, .. })) => match kind {
            ChangeKind::Created => "created",
            ChangeKind::Edited => "edited",
        },
        StepState::Ended(StepResult::Failed) => "failed",
        StepState::Ended(StepResult::Denied) => "denied",
        StepState::Ended(StepResult::Stopped) => "stopped",
        StepState::Running | StepState::Waiting | StepState::Ended(StepResult::Unknown) => {
            "unknown"
        }
    }
}

fn entry(
    connection: &Connection,
    session: SessionId,
    row: &Row<'_>,
) -> Result<Entry, StorageError> {
    let text = || row.get::<_, Arc<str>>("text");
    let step = |work: fn(Arc<str>) -> Work| -> Result<Entry, StorageError> {
        Ok(Entry::Step(Step {
            work: work(text()?),
            state: StepState::Ended(step_result(row)?),
        }))
    };
    match row.get_ref("kind")?.as_str().unwrap_or_default() {
        "request" => Ok(Entry::Request {
            number: row.get("request_number")?,
            text: text()?,
        }),
        "reply" => Ok(Entry::Reply(text()?)),
        "blocked" => Ok(Entry::Blocked(row.get("text")?)),
        FAILURE => Ok(Entry::Failure(text()?)),
        "stopped" => Ok(Entry::Stopped),
        "cut off" => Ok(Entry::CutOff),
        "memory cleared" => Ok(Entry::MemoryChange(MemoryChange::Cleared)),
        "memory compacted" => Ok(Entry::MemoryChange(MemoryChange::Compacted)),
        "look" => look(connection, session, row.get("position")?),
        "edit" => step(Work::Edit),
        "write" => step(Work::Write),
        "run" => step(Work::Run),
        "delegate" => step(Work::Delegate),
        "fetch" => step(Work::Fetch),
        "use tool" => step(Work::UseTool),
        _ => Err(StorageError::Damaged("an entry has no known kind")),
    }
}

fn step_result(row: &Row<'_>) -> Result<StepResult, StorageError> {
    let changed = |kind| -> Result<StepResult, StorageError> {
        Ok(StepResult::Changed(FileChange {
            file: row.get("changed_file")?,
            kind,
            added: row.get("lines_added")?,
            removed: row.get("lines_removed")?,
        }))
    };
    match row.get_ref("result")?.as_str().unwrap_or_default() {
        "created" => changed(ChangeKind::Created),
        "edited" => changed(ChangeKind::Edited),
        result => result_without_a_change(result),
    }
}

fn result_without_a_change(result: &str) -> Result<StepResult, StorageError> {
    match result {
        "done" => Ok(StepResult::Done),
        "failed" => Ok(StepResult::Failed),
        "denied" => Ok(StepResult::Denied),
        "stopped" => Ok(StepResult::Stopped),
        "unknown" => Ok(StepResult::Unknown),
        _ => Err(StorageError::Damaged("a step has no known result")),
    }
}

fn look(
    connection: &Connection,
    session: SessionId,
    position: usize,
) -> Result<Entry, StorageError> {
    let mut select = connection.prepare_cached(
        "SELECT kind, text, result FROM looked_at
         WHERE session = ?1 AND position = ?2 ORDER BY place",
    )?;
    let mut looked_at = select.query(params![session.0, position])?;
    let mut tries = Vec::new();
    while let Some(row) = looked_at.next()? {
        let target = match row.get_ref("kind")?.as_str().unwrap_or_default() {
            "file" => Target::File(row.get("text")?),
            "pattern" => Target::Pattern(row.get("text")?),
            _ => return Err(StorageError::Damaged("a look has no known kind")),
        };
        let result = result_without_a_change(row.get_ref("result")?.as_str().unwrap_or_default())?;
        tries.push((target, result));
    }
    Ok(Entry::Look(Look::restore(tries)))
}
