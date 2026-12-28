use super::{
    GitError,
    command::{ask, git},
    listed::worktrees,
};
use platform::folder;
use std::{path::Path, sync::Arc};

const WHERE_IT_IS: [&str; 5] = [
    "rev-parse",
    "--path-format=absolute",
    "--show-toplevel",
    "--git-dir",
    "--git-common-dir",
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Project(Arc<Path>);

impl Project {
    pub fn containing(folder: &Path) -> Result<Self, GitError> {
        let answer = ask(git(folder).args(WHERE_IT_IS))?;
        let mut lines = answer.split(|byte| *byte == b'\n');
        let (Some(top), Some(own_data), Some(shared_data)) =
            (lines.next(), lines.next(), lines.next())
        else {
            return Err(GitError::Unreadable);
        };
        if own_data == shared_data {
            return Ok(Self(folder::from_bytes(top.to_vec()).into()));
        }
        let main = worktrees(folder)?.into_iter().next();
        let main = main.ok_or(GitError::Unreadable)?;
        Ok(Self(main.folder.into()))
    }

    pub fn saved(folder: Arc<Path>) -> Self {
        Self(folder)
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }
}
