use std::{
    error::Error,
    fmt::{self, Display, Formatter},
    io,
    path::PathBuf,
    process::ExitStatus,
};

#[derive(Debug)]
pub enum Refusal {
    Said(String),
    Silent { code: i32 },
}

#[derive(Debug)]
pub enum GitError {
    NotStarted(io::Error),
    Folder(io::Error),
    WorktreeInclude(io::Error),
    Refused(Refusal),
    Killed(ExitStatus),
    Unreadable,
    TookTooLong,
    Stopped,
    NoCommits,
    ProjectIsGone(PathBuf),
}

impl GitError {
    pub fn is_an_answer(&self) -> bool {
        match self {
            Self::Refused(_) => true,
            Self::NotStarted(_)
            | Self::Folder(_)
            | Self::WorktreeInclude(_)
            | Self::Killed(_)
            | Self::Unreadable
            | Self::TookTooLong
            | Self::Stopped
            | Self::NoCommits
            | Self::ProjectIsGone(_) => false,
        }
    }
}

impl Display for GitError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotStarted(error) => write!(formatter, "Marimba couldn't run Git: {error}."),
            Self::Folder(error) => write!(formatter, "Its folder couldn't be created: {error}."),
            Self::WorktreeInclude(error) => {
                write!(formatter, "Its .worktreeinclude couldn't be read: {error}.")
            }
            Self::Refused(Refusal::Said(reason)) => write!(formatter, "Git said: {reason}"),
            Self::Refused(Refusal::Silent { code }) => {
                write!(formatter, "Git gave no reason (code {code}).")
            }
            Self::Killed(status) => write!(formatter, "Git stopped unexpectedly ({status})."),
            Self::Unreadable => write!(formatter, "Marimba couldn't read Git's answer."),
            Self::TookTooLong => write!(formatter, "Git took too long."),
            Self::Stopped => write!(formatter, "You stopped it."),
            Self::NoCommits => write!(
                formatter,
                "The project has no commits to start from. Make one, then send the message again."
            ),
            Self::ProjectIsGone(folder) => write!(
                formatter,
                "The folder {} isn't there any more.",
                folder.display()
            ),
        }
    }
}

impl Error for GitError {}
