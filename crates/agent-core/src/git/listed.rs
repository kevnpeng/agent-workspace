use super::{
    GitError,
    command::{ask, git},
};
use platform::folder;
use std::path::{Path, PathBuf};

pub struct Listed {
    pub folder: PathBuf,
    pub lock: Option<Vec<u8>>,
}

pub fn worktrees(project: &Path) -> Result<Vec<Listed>, GitError> {
    let answer = ask(git(project).args(["worktree", "list", "--porcelain", "-z"]))?;
    let mut worktrees: Vec<Listed> = Vec::new();
    for detail in answer.split(|byte| *byte == 0) {
        if let Some(path) = detail.strip_prefix(b"worktree ") {
            worktrees.push(Listed {
                folder: folder::from_bytes(path.to_vec()),
                lock: None,
            });
        } else if let Some(reason) = detail.strip_prefix(b"locked ")
            && let Some(worktree) = worktrees.last_mut()
        {
            worktree.lock = Some(reason.to_vec());
        }
    }
    Ok(worktrees)
}
