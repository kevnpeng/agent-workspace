use rusqlite::ErrorCode;
use std::{
    error::Error,
    fmt::{self, Display, Formatter},
    io,
};

#[derive(Debug)]
pub enum StorageError {
    InUse,
    FromANewerVersion,
    Damaged(&'static str),
    Folder(io::Error),
    Database(rusqlite::Error),
}

impl Display for StorageError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InUse => write!(formatter, "another Marimba is using them"),
            Self::FromANewerVersion => write!(formatter, "a newer Marimba saved them"),
            Self::Damaged(problem) => write!(formatter, "the saved data is damaged ({problem})"),
            Self::Folder(error) => write!(formatter, "{error}"),
            Self::Database(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for StorageError {}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy) => Self::InUse,
            _ => Self::Database(error),
        }
    }
}
