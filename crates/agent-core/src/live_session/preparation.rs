use crate::git::{GitError, Notice, Stop, Worktree};

#[must_use = "the session waits until it has run"]
pub struct Preparation {
    pub(super) worktree: Worktree,
    pub(super) stop: Stop,
}

pub struct Prepared(pub(super) Result<Vec<Notice>, GitError>);

impl Preparation {
    pub fn run(self) -> Prepared {
        Prepared(self.worktree.make(&self.stop))
    }
}
