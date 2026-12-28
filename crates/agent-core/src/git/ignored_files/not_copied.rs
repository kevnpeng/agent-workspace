use std::{
    fmt::{self, Display, Formatter},
    io,
    path::{Path, PathBuf},
};

const NAMED: usize = 3;

pub enum Reason {
    LinksOutOfTheWorktree,
    IsARepository,
    WouldNotBeIgnored,
    IsSomethingElse,
    LinksToSomethingNotCopied,
    Failed(io::Error),
}

#[derive(Default)]
pub struct NotCopied(Vec<(PathBuf, Reason)>);

impl NotCopied {
    pub fn add(&mut self, file: PathBuf, reason: Reason) {
        self.0.push((file, reason));
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Display for NotCopied {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for (number, (file, reason)) in self.0.iter().take(NAMED).enumerate() {
            if number > 0 {
                write!(formatter, ", ")?;
            }
            write!(formatter, "{} ({reason})", on_one_line(file))?;
        }
        match self.0.len().saturating_sub(NAMED) {
            0 => Ok(()),
            more => write!(formatter, ", and {more} more"),
        }
    }
}

impl From<io::Error> for Reason {
    fn from(error: io::Error) -> Self {
        Self::Failed(error)
    }
}

impl Display for Reason {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LinksOutOfTheWorktree => write!(formatter, "it would link out of the worktree"),
            Self::IsARepository => write!(formatter, "it's another repository"),
            Self::WouldNotBeIgnored => write!(formatter, "the session's branch doesn't ignore it"),
            Self::IsSomethingElse => {
                write!(formatter, "the session's branch has something else there")
            }
            Self::LinksToSomethingNotCopied => {
                write!(formatter, "it links to something that wasn't copied")
            }
            Self::Failed(error) => write!(formatter, "{error}"),
        }
    }
}

fn on_one_line(file: &Path) -> String {
    let name = file.to_string_lossy();
    name.replace(char::is_control, "\u{fffd}")
}
