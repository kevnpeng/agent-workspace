use super::GitError;
use std::{
    os::unix::process::CommandExt,
    process::{Child, Command, ExitStatus},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

#[derive(Clone, Default)]
pub struct Stop(Arc<Mutex<State>>);

#[derive(Default, PartialEq, Eq)]
enum State {
    #[default]
    NothingToEnd,
    Running {
        group: u32,
    },
    Asked,
}

impl Stop {
    pub fn ask(&self) {
        let mut state = self.state();
        if let State::Running { group } = *state {
            platform::terminate_group(group).ok();
        }
        *state = State::Asked;
    }

    pub fn is_asked(&self) -> bool {
        *self.state() == State::Asked
    }

    pub fn start(&self, command: &mut Command) -> Result<Child, GitError> {
        let mut state = self.state();
        if *state == State::Asked {
            return Err(GitError::Stopped);
        }
        let started = command.process_group(0).spawn();
        let started = started.map_err(GitError::NotStarted)?;
        *state = State::Running {
            group: started.id(),
        };
        Ok(started)
    }

    pub fn ended(&self, command: &mut Child) -> Result<Option<ExitStatus>, GitError> {
        let mut state = self.state();
        let ended = command.try_wait().map_err(GitError::NotStarted)?;
        if ended.is_some() && *state != State::Asked {
            *state = State::NothingToEnd;
        }
        Ok(ended)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
