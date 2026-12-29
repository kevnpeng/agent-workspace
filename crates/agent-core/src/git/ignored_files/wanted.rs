use super::{
    listing::Listing,
    patterns::{Pattern, Patterns},
};
use crate::git::{
    GitError, Refusal, Stop,
    command::{ask, ask_until_stopped, git, work},
};
use platform::folder;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

const FOLDERS_AT_ONCE: usize = 500;
const SCRATCH: &str = "marimba-worktreeinclude";
const INCLUDE: &str = ".git/worktreeinclude";

#[derive(Default)]
pub struct Wanted {
    pub files: Vec<PathBuf>,
    pub repositories: Vec<PathBuf>,
    pub not_searched: Option<GitError>,
}

pub fn wanted(project: &Path, worktree: &Path, stop: &Stop) -> Result<Wanted, GitError> {
    let patterns = Patterns::of(project)?;
    if patterns.all.is_empty() || !has_checkout(project)? {
        return Ok(Wanted::default());
    }
    let ignored = all_ignored(project, stop)?;
    let matching = matching(&patterns, &ignored, worktree, stop)?;
    let mut wanted = Wanted::default();
    let mut to_search: BTreeMap<Vec<Pattern>, Vec<PathBuf>> = BTreeMap::new();
    for folder in ignored.folders {
        let patterns = if matching.contains(&folder) {
            patterns.all.clone()
        } else {
            patterns.reaching_into(&folder)
        };
        if patterns.is_empty() {
            continue;
        }
        if project.join(&folder).join(".git").exists() {
            wanted.repositories.push(folder);
        } else {
            to_search.entry(patterns).or_default().push(folder);
        }
    }
    let files = ignored.files.into_iter();
    wanted.files = files.filter(|file| matching.contains(file)).collect();
    for (patterns, folders) in &to_search {
        for folders in folders.chunks(FOLDERS_AT_ONCE) {
            wanted.search(folders, patterns, project, stop)?;
        }
    }
    wanted.files.sort_unstable();
    Ok(wanted)
}

impl Wanted {
    fn search(
        &mut self,
        folders: &[PathBuf],
        patterns: &[Pattern],
        project: &Path,
        stop: &Stop,
    ) -> Result<(), GitError> {
        let mut list = git(project);
        list.args(["--literal-pathspecs", "ls-files", "-z"])
            .args(["--others", "--ignored"]);
        for pattern in patterns {
            pattern.give(&mut list);
        }
        let answer = ask_until_stopped(list.arg("--").args(folders), stop)?;
        let found = Listing::parse(&answer.output);
        self.files.extend(found.files);
        self.repositories.extend(found.folders);
        if !answer.complaint.is_empty() {
            self.not_searched = Some(GitError::Refused(Refusal::Said(answer.complaint)));
        }
        Ok(())
    }
}

fn has_checkout(project: &Path) -> Result<bool, GitError> {
    let answer = ask(git(project).args(["rev-parse", "--is-inside-work-tree"]))?;
    Ok(answer.trim_ascii() == b"true")
}

fn all_ignored(project: &Path, stop: &Stop) -> Result<Listing, GitError> {
    let mut list = git(project);
    list.args(["ls-files", "-z", "--others", "--ignored"])
        .args(["--exclude-standard", "--directory"]);
    let mut listing = Listing::parse(&ask_until_stopped(&mut list, stop)?.output);
    let folders = Listing {
        files: Vec::new(),
        folders: listing.folders,
    };
    let ignored = folders.ignored_by(&mut git(project), stop)?;
    listing.folders = folders.folders;
    listing.folders.retain(|folder| ignored.contains(folder));
    Ok(listing)
}

fn matching(
    patterns: &Patterns,
    ignored: &Listing,
    worktree: &Path,
    stop: &Stop,
) -> Result<HashSet<PathBuf>, GitError> {
    let own_data = ask(git(worktree).args(["rev-parse", "--absolute-git-dir"]))?;
    let own_data = own_data.strip_suffix(b"\n").unwrap_or(&own_data);
    let scratch = folder::from_bytes(own_data.to_vec()).join(SCRATCH);
    let include = scratch.join(INCLUDE);
    let mut start = git(worktree);
    start.args(["init", "--quiet", "--template="]).arg(&scratch);
    let matching = work(&mut start, None, stop)
        .and_then(|()| fs::write(&include, &patterns.contents).map_err(GitError::Folder))
        .and_then(|()| {
            let mut check = git(&scratch);
            check.args(["-c", &format!("core.excludesFile={INCLUDE}")]);
            ignored.ignored_by(&mut check, stop)
        });
    fs::remove_dir_all(scratch).ok();
    matching
}
