#[cfg(test)]
mod a_vanished_file_is_not_missed;
mod copying;
mod listing;
mod not_copied;
mod patterns;
mod wanted;

pub use not_copied::NotCopied;

use super::{GitError, Notice, Stop};
use std::path::Path;

pub fn copy(project: &Path, worktree: &Path, stop: &Stop) -> Result<Vec<Notice>, GitError> {
    match copy_wanted(project, worktree, stop) {
        Err(GitError::Stopped) => Err(GitError::Stopped),
        Err(error) => Ok(vec![Notice::IgnoredFilesNotFound(error)]),
        Ok(notices) => Ok(notices),
    }
}

fn copy_wanted(project: &Path, worktree: &Path, stop: &Stop) -> Result<Vec<Notice>, GitError> {
    let mut wanted = wanted::wanted(project, worktree, stop)?;
    let not_searched = wanted.not_searched.take();
    let not_copied = copying::copy_all(wanted, project, worktree, stop)?;
    let not_copied = (!not_copied.is_empty()).then_some(Notice::IgnoredFilesNotCopied(not_copied));
    let not_searched = not_searched.map(Notice::IgnoredFilesNotFound);
    Ok(not_copied.into_iter().chain(not_searched).collect())
}
