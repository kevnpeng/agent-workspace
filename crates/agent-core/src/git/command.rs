use super::{GitError, Refusal, Stop};
use std::{
    env,
    fs::{self, File},
    hash::{BuildHasher, RandomState},
    io::{self, Read, Seek, Write},
    path::Path,
    process::{Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

const BETWEEN_LOOKS: Duration = Duration::from_millis(10);
const POINT_ELSEWHERE: [&str; 4] = [
    "GIT_DIR",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_WORK_TREE",
];

pub struct Answer {
    pub output: Vec<u8>,
    pub complaint: String,
}

pub fn git(folder: &Path) -> Command {
    let mut git = Command::new("git");
    git.arg("-C")
        .arg(folder)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    for variable in POINT_ELSEWHERE {
        git.env_remove(variable);
    }
    platform::block_no_signals(&mut git);
    git
}

pub fn ask(git: &mut Command) -> Result<Vec<u8>, GitError> {
    let answer = git.output().map_err(GitError::NotStarted)?;
    check(answer.status, &answer.stderr)?;
    Ok(answer.stdout)
}

pub fn give_input(git: &mut Command, input: &[u8]) -> Result<(), GitError> {
    let mut file = unnamed_file().map_err(GitError::NotStarted)?;
    file.write_all(input)
        .and_then(|()| file.rewind())
        .map_err(GitError::NotStarted)?;
    git.stdin(file);
    Ok(())
}

pub fn ask_until_stopped(git: &mut Command, stop: &Stop) -> Result<Answer, GitError> {
    let mut file = unnamed_file().map_err(GitError::NotStarted)?;
    git.stdout(file.try_clone().map_err(GitError::NotStarted)?);
    let complaint = finish(git, None, stop)?;
    let mut output = Vec::new();
    file.rewind()
        .and_then(|()| file.read_to_end(&mut output))
        .map_err(|_| GitError::Unreadable)?;
    Ok(Answer { output, complaint })
}

pub fn work(git: &mut Command, patience: Option<Duration>, stop: &Stop) -> Result<(), GitError> {
    finish(git.stdout(Stdio::null()), patience, stop)?;
    Ok(())
}

fn finish(git: &mut Command, patience: Option<Duration>, stop: &Stop) -> Result<String, GitError> {
    let mut complaints = unnamed_file().map_err(GitError::NotStarted)?;
    git.stderr(complaints.try_clone().map_err(GitError::NotStarted)?);
    let mut git = stop.start(git)?;
    let started = Instant::now();
    let mut is_late = false;
    let status = loop {
        if let Some(status) = stop.ended(&mut git)? {
            break status;
        }
        if !is_late && patience.is_some_and(|patience| started.elapsed() > patience) {
            is_late = true;
            platform::terminate_group(git.id()).ok();
        }
        thread::sleep(BETWEEN_LOOKS);
    };
    if stop.is_asked() {
        return Err(GitError::Stopped);
    }
    if is_late {
        return Err(GitError::TookTooLong);
    }
    let mut complaint = Vec::new();
    complaints.rewind().ok();
    complaints.read_to_end(&mut complaint).ok();
    check(status, &complaint)?;
    Ok(String::from_utf8_lossy(&complaint).trim().to_owned())
}

fn unnamed_file() -> io::Result<File> {
    let name = format!("marimba-git-{:016x}", RandomState::new().hash_one(()));
    let path = env::temp_dir().join(name);
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    fs::remove_file(path)?;
    Ok(file)
}

fn check(status: ExitStatus, complaint: &[u8]) -> Result<(), GitError> {
    if status.success() {
        return Ok(());
    }
    let complaint = String::from_utf8_lossy(complaint);
    Err(match (status.code(), complaint.trim()) {
        (None, _) => GitError::Killed(status),
        (Some(code), "") => GitError::Refused(Refusal::Silent { code }),
        (Some(_), complaint) => GitError::Refused(Refusal::Said(complaint.to_owned())),
    })
}
