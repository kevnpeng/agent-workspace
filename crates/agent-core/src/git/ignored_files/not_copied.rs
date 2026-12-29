use crate::Notice;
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

    pub fn notice(&self) -> Notice {
        let amount = self.0.len();
        let headline = if amount == 1 {
            "1 ignored file wasn't copied into this session".into()
        } else {
            format!("{amount} ignored files weren't copied into this session").into()
        };
        let named = self.0.iter().take(NAMED);
        let named = named.map(|(file, reason)| format!("{}: {reason}", on_one_line(file)).into());
        let others = amount.saturating_sub(NAMED);
        let others = (others > 0).then(|| format!("and {others} more").into());
        let what_to_do = if amount == 1 {
            "Copy it into the worktree yourself if this session needs it."
        } else {
            "Copy them into the worktree yourself if this session needs them."
        };
        Notice {
            headline,
            details: named.chain(others).chain([what_to_do.into()]).collect(),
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
            Self::LinksOutOfTheWorktree => {
                write!(formatter, "it's a link that leads outside the worktree")
            }
            Self::IsARepository => write!(formatter, "it's another repository"),
            Self::WouldNotBeIgnored => write!(formatter, "the session's branch doesn't ignore it"),
            Self::IsSomethingElse => {
                write!(formatter, "the session's branch has something else there")
            }
            Self::LinksToSomethingNotCopied => {
                write!(formatter, "it links to something that wasn't copied")
            }
            Self::Failed(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                write!(formatter, "Marimba isn't allowed to copy it")
            }
            Self::Failed(error) => write!(formatter, "{error}"),
        }
    }
}

fn on_one_line(file: &Path) -> String {
    let name = file.to_string_lossy();
    name.replace(char::is_control, "\u{fffd}")
}
