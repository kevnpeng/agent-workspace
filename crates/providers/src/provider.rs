use crate::{
    agent::{self, Agent, Events},
    claude,
};
use std::{io, path::PathBuf, sync::Arc};
use tokio::runtime::{Builder, Runtime};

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

    pub fn start(&self, folder: PathBuf, request: Arc<str>) -> (Agent, Events) {
        let executable = self.executable.clone();
        let (agent, events) = agent::connect(|instructions, stop_turn, outbox| {
            self.agent_io.spawn(claude::run(
                executable,
                folder,
                instructions,
                stop_turn,
                outbox,
            ))
        });
        let line = agent.free_line().expect("a new agent has nothing unsent");
        line.send(request);
        (agent, events)
    }
}
