use super::{
    GitError, Project, SetupProblem, Stop,
    command::{ask, git, work},
    ignored_files,
    listed::worktrees,
};
use std::{
    fs,
    hash::{BuildHasher, RandomState},
    path::Path,
    process::Command,
    sync::Arc,
    time::Duration,
};

const FETCH_PATIENCE: Duration = Duration::from_secs(20);
const LONGEST_NAME: usize = 40;
const REMOTE: &str = "origin";
const LATEST: &str = "origin/HEAD";
const NOTICE_A_NEW_DEFAULT_BRANCH: &str = "remote.origin.followRemoteHEAD=always";
const BEING_MADE: &str = "Marimba is making it";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    pub project: Project,
    pub folder: Arc<Path>,
}

#[derive(PartialEq, Eq)]
enum Progress {
    NotMade,
    HalfMade,
    FolderIsGone,
    Ready,
}

struct Start {
    commit: &'static str,
    problem: Option<SetupProblem>,
}

impl Worktree {
    pub fn new(project: Project, worktrees: &Path, request: &str) -> Self {
        let number = RandomState::new().hash_one(()) & 0xff_ffff;
        let name = format!("{}-{number:06x}", first_words(request));
        let of_project = worktrees.join(project.folder().file_name().unwrap_or_default());
        Self {
            folder: of_project.join(name).into(),
            project,
        }
    }

    pub(crate) fn make(&self, stop: &Stop) -> Result<Vec<SetupProblem>, GitError> {
        if !self.project.folder().is_dir() {
            return Err(GitError::ProjectIsGone(self.project.folder().to_owned()));
        }
        let progress = self.progress()?;
        if progress == Progress::Ready {
            return Ok(Vec::new());
        }
        let branch = self.branch();
        if progress != Progress::NotMade {
            let mut remove = self.git();
            remove.args(["worktree", "remove", "--force", "--force"]);
            work(remove.arg(&*self.folder), None, stop)?;
        }
        if progress == Progress::HalfMade {
            ask(self.git().args(["branch", "--quiet", "-D", &branch])).ok();
        }
        if let Some(parent) = self.folder.parent() {
            fs::create_dir_all(parent).map_err(GitError::Folder)?;
        }
        let mut problems: Vec<SetupProblem> = if self.has_commit(&format!("refs/heads/{branch}"))? {
            let hook_failed = self.add(|add| add.arg(&*self.folder).arg(&branch), stop)?;
            hook_failed.into_iter().collect()
        } else {
            let start = self.start(stop)?;
            let new_branch = ["--no-track", "-b", &branch];
            let hook_failed = self.add(
                |add| add.args(new_branch).arg(&*self.folder).arg(start.commit),
                stop,
            )?;
            start.problem.into_iter().chain(hook_failed).collect()
        };
        problems.extend(ignored_files::copy(
            self.project.folder(),
            &self.folder,
            stop,
        )?);
        ask(self.git().args(["worktree", "unlock"]).arg(&*self.folder))?;
        if stop.is_asked() {
            return Err(GitError::Stopped);
        }
        Ok(problems)
    }

    fn add(
        &self,
        what: impl FnOnce(&mut Command) -> &mut Command,
        stop: &Stop,
    ) -> Result<Option<SetupProblem>, GitError> {
        let mut add = self.git();
        add.args(["worktree", "add", "--quiet", "--lock"])
            .args(["--reason", BEING_MADE]);
        match work(what(&mut add), None, stop) {
            Ok(()) => Ok(None),
            Err(error) if error.is_an_answer() && self.progress()? == Progress::HalfMade => {
                Ok(Some(SetupProblem::HookFailed(error)))
            }
            Err(error) => Err(error),
        }
    }

    fn start(&self, stop: &Stop) -> Result<Start, GitError> {
        let has_remote = self.has_remote()?;
        let not_fetched = if has_remote {
            match self.fetch(stop) {
                Err(GitError::Stopped) => return Err(GitError::Stopped),
                fetched => fetched.err(),
            }
        } else {
            None
        };
        if has_remote && self.has_commit(LATEST)? {
            Ok(Start {
                commit: LATEST,
                problem: not_fetched.map(SetupProblem::NotFetched),
            })
        } else if self.has_commit("HEAD")? {
            Ok(Start {
                commit: "HEAD",
                problem: has_remote.then_some(SetupProblem::StartedFromTheCheckout(not_fetched)),
            })
        } else {
            Err(GitError::NoCommits)
        }
    }

    fn fetch(&self, stop: &Stop) -> Result<(), GitError> {
        let fetch = || self.fetch_once(stop);
        match fetch() {
            Err(error) if error.is_an_answer() => fetch(),
            fetched => fetched,
        }
    }

    fn fetch_once(&self, stop: &Stop) -> Result<(), GitError> {
        let mut fetch = self.git();
        fetch
            .args(["-c", NOTICE_A_NEW_DEFAULT_BRANCH])
            .args(["fetch", "--quiet", REMOTE]);
        work(&mut fetch, Some(FETCH_PATIENCE), stop)
    }

    fn progress(&self) -> Result<Progress, GitError> {
        let listed = worktrees(self.project.folder())?;
        let ours = listed
            .into_iter()
            .find(|listed| listed.folder.file_name() == self.folder.file_name());
        Ok(match ours {
            None => Progress::NotMade,
            Some(ours) if ours.lock.as_deref() == Some(BEING_MADE.as_bytes()) => Progress::HalfMade,
            Some(_) if self.folder.is_dir() => Progress::Ready,
            Some(_) => Progress::FolderIsGone,
        })
    }

    fn branch(&self) -> String {
        let name = self.folder.file_name().unwrap_or_default();
        format!("marimba/{}", name.to_string_lossy())
    }

    fn has_remote(&self) -> Result<bool, GitError> {
        let remotes = ask(self.git().arg("remote"))?;
        let mut remotes = remotes.split(|byte| *byte == b'\n');
        Ok(remotes.any(|remote| remote == REMOTE.as_bytes()))
    }

    fn has_commit(&self, name: &str) -> Result<bool, GitError> {
        let commit = format!("{name}^{{commit}}");
        let look = ["rev-parse", "--verify", "--quiet", &commit];
        match ask(self.git().args(look)) {
            Ok(_) => Ok(true),
            Err(error) if error.is_an_answer() => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn git(&self) -> Command {
        git(self.project.folder())
    }
}

fn first_words(request: &str) -> String {
    let mut name = String::new();
    let words = request
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty());
    for word in words {
        if name.len() + word.len() >= LONGEST_NAME {
            break;
        }
        if !name.is_empty() {
            name.push('-');
        }
        name.push_str(&word.to_ascii_lowercase());
    }
    if name.is_empty() {
        name.push_str("session");
    }
    name
}
