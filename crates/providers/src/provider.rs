use crate::{
    agent::{self, Agent, Events},
    claude,
};
use session_model::Grant;
use std::{io, path::PathBuf, sync::Arc};
use tokio::runtime::{Builder, Runtime};

pub struct Launch {
    pub folder: PathBuf,
    pub resume_from: Option<Arc<str>>,
    pub allowed: Vec<Grant>,
}

pub struct Provider {
    executable: PathBuf,
    agent_io: Runtime,
}

impl Provider {
    pub fn installed() -> io::Result<Self> {
        Self::at(claude::EXECUTABLE.into())
    }

    pub fn at(executable: PathBuf) -> io::Result<Self> {
        let agent_io = Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("agent-io")
            .enable_io()
            .build()?;
        Ok(Self {
            executable,
            agent_io,
        })
    }

    pub fn name(&self) -> &'static str {
        claude::NAME
    }

    pub fn start(&self, launch: Launch, request: Arc<str>) -> (Agent, Events) {
        let executable = self.executable.clone();
        agent::connect(request, |instructions, stop_turn, outbox| {
            self.agent_io.spawn(claude::run(
                executable,
                launch,
                instructions,
                stop_turn,
                outbox,
            ))
        })
    }
}
