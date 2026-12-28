use super::{GitError, ignored_files::NotCopied};
use crate::Notice;

pub enum SetupProblem {
    NotFetched(GitError),
    StartedFromTheCheckout(Option<GitError>),
    HookFailed(GitError),
    IgnoredFilesNotFound(GitError),
    IgnoredFilesNotCopied(NotCopied),
}

impl SetupProblem {
    pub fn notice(&self) -> Notice {
        match self {
            Self::NotFetched(error) => explained(
                "Started from the code you last fetched",
                "Marimba couldn't fetch from origin.",
                Some(first_line(error)),
            ),
            Self::StartedFromTheCheckout(error) => explained(
                "Started from the project's current commit",
                "Marimba couldn't find origin's default branch.",
                error.as_ref().map(first_line),
            ),
            Self::HookFailed(error) => explained(
                "The post-checkout hook failed",
                "This session's worktree may not be fully set up.",
                Some(what_the_hook_said(error)),
            ),
            Self::IgnoredFilesNotFound(error) => explained(
                "Files such as .env may be missing",
                "Marimba couldn't work out which ignored files to copy.",
                Some(first_line(error)),
            ),
            Self::IgnoredFilesNotCopied(files) => files.notice(),
        }
    }
}

fn explained(headline: &str, what_happened: &str, why: Option<String>) -> Notice {
    Notice {
        headline: headline.into(),
        details: [Some(what_happened.into()), why.map(Into::into)]
            .into_iter()
            .flatten()
            .collect(),
    }
}

fn what_the_hook_said(error: &GitError) -> String {
    match error {
        GitError::Refused(reason) => {
            let reason = reason.lines().next().unwrap_or_default();
            format!("The hook said: {reason}")
        }
        GitError::RefusedSilently(code) => format!("The hook gave no reason (code {code})."),
        GitError::NotStarted(_)
        | GitError::Folder(_)
        | GitError::WorktreeInclude(_)
        | GitError::Killed(_)
        | GitError::Unreadable
        | GitError::TookTooLong
        | GitError::Stopped
        | GitError::NoCommits
        | GitError::ProjectIsGone(_) => first_line(error),
    }
}

fn first_line(error: &GitError) -> String {
    let why = error.to_string();
    why.lines().next().unwrap_or_default().to_owned()
}
