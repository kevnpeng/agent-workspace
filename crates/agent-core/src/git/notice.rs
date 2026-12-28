use super::GitError;
use std::fmt::{self, Display, Formatter};

pub enum Notice {
    NotFetched(GitError),
    StartedFromTheCheckout(Option<GitError>),
    HookFailed(GitError),
}

impl Display for Notice {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (what_happened, why) = match self {
            Self::NotFetched(error) => (
                "This session started from the code you last fetched, because Marimba couldn't fetch anything newer.",
                Some(error),
            ),
            Self::StartedFromTheCheckout(error) => (
                "This session started from the commit the project has checked out, because Marimba couldn't find the default branch of origin.",
                error.as_ref(),
            ),
            Self::HookFailed(error) => (
                "The project's post-checkout hook failed, so this session's worktree may not be fully set up.",
                Some(error),
            ),
        };
        write!(formatter, "{what_happened}")?;
        let why = why.map(GitError::to_string).unwrap_or_default();
        match why.lines().next() {
            Some(first_line) => write!(formatter, " {first_line}"),
            None => Ok(()),
        }
    }
}
