use super::{GitError, ignored_files::NotCopied};
use std::fmt::{self, Display, Formatter};

pub enum Notice {
    NotFetched(GitError),
    StartedFromTheCheckout(Option<GitError>),
    HookFailed(GitError),
    IgnoredFilesNotFound(GitError),
    IgnoredFilesNotCopied(NotCopied),
}

impl Display for Notice {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (what_happened, why) = match self {
            Self::NotFetched(error) => (
                "This session started from the code you last fetched, because Marimba couldn't fetch anything newer.",
                Some(first_line(error)),
            ),
            Self::StartedFromTheCheckout(error) => (
                "This session started from the commit the project has checked out, because Marimba couldn't find the default branch of origin.",
                error.as_ref().map(first_line),
            ),
            Self::HookFailed(error) => (
                "The project's post-checkout hook failed, so this session's worktree may not be fully set up.",
                Some(first_line(error)),
            ),
            Self::IgnoredFilesNotFound(error) => (
                "This session's worktree may be missing files such as .env, because Marimba couldn't work out which ignored files to copy.",
                Some(first_line(error)),
            ),
            Self::IgnoredFilesNotCopied(files) => (
                "This session's worktree is missing ignored files that Marimba couldn't copy:",
                Some(format!("{files}.")),
            ),
        };
        write!(formatter, "{what_happened}")?;
        match why {
            Some(why) => write!(formatter, " {why}"),
            None => Ok(()),
        }
    }
}

fn first_line(error: &GitError) -> String {
    let why = error.to_string();
    why.lines().next().unwrap_or_default().to_owned()
}
