use crate::git::{
    GitError, Refusal, Stop,
    command::{ask_until_stopped, give_input},
};
use platform::folder;
use std::{collections::HashSet, path::PathBuf, process::Command};

const NONE_ARE_IGNORED: i32 = 1;
const NOT_A_PATHSPEC: &[u8] = b"./";

#[derive(Default)]
pub struct Listing {
    pub files: Vec<PathBuf>,
    pub folders: Vec<PathBuf>,
}

impl Listing {
    pub fn parse(answer: &[u8]) -> Self {
        let mut listing = Self::default();
        for path in paths(answer) {
            match path.strip_suffix(b"/") {
                Some(folder) => listing.folders.push(folder::from_bytes(folder.to_vec())),
                None => listing.files.push(folder::from_bytes(path.to_vec())),
            }
        }
        listing
    }

    pub fn ignored_by(&self, git: &mut Command, stop: &Stop) -> Result<HashSet<PathBuf>, GitError> {
        let mut input = Vec::new();
        for (paths, end) in [(&self.files, &b"\0"[..]), (&self.folders, b"/\0")] {
            for path in paths {
                input.extend(NOT_A_PATHSPEC);
                input.extend(folder::to_bytes(path));
                input.extend(end);
            }
        }
        if input.is_empty() {
            return Ok(HashSet::new());
        }
        give_input(git, &input)?;
        match ask_until_stopped(git.args(["check-ignore", "-z", "--stdin"]), stop) {
            Ok(answer) => Ok(paths(&answer.output)
                .filter_map(|path| path.strip_prefix(NOT_A_PATHSPEC))
                .map(|path| folder::from_bytes(path.to_vec()))
                .collect()),
            Err(GitError::Refused(Refusal::Silent {
                code: NONE_ARE_IGNORED,
            })) => Ok(HashSet::new()),
            Err(error) => Err(error),
        }
    }
}

pub fn paths(answer: &[u8]) -> impl Iterator<Item = &[u8]> {
    answer
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
}
