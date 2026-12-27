use super::StorageError;
use rusqlite::{Connection, Row};
use session_model::AgentProcess;

pub fn end(connection: &Connection) -> Result<(), StorageError> {
    let mut select = connection.prepare(
        "SELECT process_id, process_started_at FROM session WHERE process_id IS NOT NULL",
    )?;
    let mut rows = select.query([])?;
    while let Some(row) = rows.next()? {
        if let Some(AgentProcess { id, started_at }) = process(row)? {
            platform::end(id, started_at)
                .map_err(|_| StorageError::InUseByAgent { process_id: id })?;
        }
    }
    connection.execute(
        "UPDATE session SET process_id = NULL, process_started_at = NULL
         WHERE process_id IS NOT NULL",
        [],
    )?;
    Ok(())
}

pub fn process(row: &Row<'_>) -> rusqlite::Result<Option<AgentProcess>> {
    let id: Option<u32> = row.get("process_id")?;
    let started_at: Option<u64> = row.get("process_started_at")?;
    Ok(id
        .zip(started_at)
        .map(|(id, started_at)| AgentProcess { id, started_at }))
}
