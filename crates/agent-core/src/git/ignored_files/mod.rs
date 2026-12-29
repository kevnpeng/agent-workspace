#[cfg(test)]
mod a_vanished_file_is_not_missed;
mod copying;
mod listing;
mod not_copied;
mod patterns;
mod wanted;

pub use not_copied::NotCopied;

use super::{GitError, SetupProblem, Stop};
use std::path::Path;

pub fn copy(project: &Path, worktree: &Path, stop: &Stop) -> Result<Vec<SetupProblem>, GitError> {
    match copy_wanted(project, worktree, stop) {
        Err(GitError::Stopped) => Err(GitError::Stopped),
        Err(error) => Ok(vec![SetupProblem::IgnoredFilesNotFound(error)]),
        Ok(problems) => Ok(problems),
    }
}

fn copy_wanted(
    project: &Path,
    worktree: &Path,
    stop: &Stop,
) -> Result<Vec<SetupProblem>, GitError> {
    let mut wanted = wanted::wanted(project, worktree, stop)?;
    let not_searched = wanted.not_searched.take();
    let not_copied = copying::copy_all(wanted, project, worktree, stop)?;
    let not_copied =
        (!not_copied.is_empty()).then_some(SetupProblem::IgnoredFilesNotCopied(not_copied));
    let not_searched = not_searched.map(SetupProblem::IgnoredFilesNotFound);
    Ok(not_copied.into_iter().chain(not_searched).collect())
}
