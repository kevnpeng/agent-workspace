use super::{Storage, StorageError, database};
use rusqlite::Connection;
use session_model::AgentProcess;
use std::{
    path::Path,
    time::{Duration, Instant},
};

const TIME_TO_CLEAN_UP: Duration = Duration::from_secs(10);

pub struct Opening {
    storage: Storage,
    leftover_agents: Vec<AgentProcess>,
}

impl Opening {
    pub fn start(file: &Path) -> Result<Self, StorageError> {
        let connection = database::open(file)?;
        Ok(Self {
            leftover_agents: still_running(&connection)?,
            storage: Storage::new(connection)?,
        })
    }

    pub fn has_leftover_agents(&self) -> bool {
        !self.leftover_agents.is_empty()
    }

    pub fn end_leftover_agents(self) -> Result<Storage, StorageError> {
        end(&self.leftover_agents, TIME_TO_CLEAN_UP)?;
        Ok(self.storage)
    }
}

fn still_running(connection: &Connection) -> Result<Vec<AgentProcess>, StorageError> {
    let mut select = connection.prepare(
        "SELECT process_id, process_started_at FROM session
         WHERE process_id IS NOT NULL AND process_started_at IS NOT NULL",
    )?;
    let last_agents = select.query_map([], |row| {
        Ok(AgentProcess {
            id: row.get(0)?,
            started_at: row.get(1)?,
        })
    })?;
    let mut running = Vec::new();
    for agent in last_agents {
        let agent = agent?;
        if platform::is_running(agent.id, agent.started_at) {
            running.push(agent);
        }
    }
    Ok(running)
}

fn end(agents: &[AgentProcess], patience: Duration) -> Result<(), StorageError> {
    for agent in agents {
        platform::ask_to_end(agent.id, agent.started_at);
    }
    let deadline = Instant::now() + patience;
    agents.iter().try_for_each(|agent| {
        platform::wait_for_end(agent.id, agent.started_at, deadline).map_err(|_| {
            StorageError::InUseByAgent {
                process_id: agent.id,
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };

    const TOO_SHORT: Duration = Duration::from_millis(50);

    #[test]
    fn an_agent_that_refuses_to_end_is_named() {
        let mut process = Command::new("sh")
            .args([
                "-c",
                "trap '' TERM; echo ready; while :; do sleep 0.01; done",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("the shell starts");
        BufReader::new(process.stdout.as_mut().expect("the output is piped"))
            .read_line(&mut String::new())
            .expect("the shell says it's ready");
        let id = process.id();
        let started_at = platform::started_at(id).expect("it is running");

        let ended = end(&[AgentProcess { id, started_at }], TOO_SHORT);
        let is_running = process.try_wait().expect("it is our process").is_none();
        process.kill().expect("it is our process");
        process.wait().expect("it ends");
        assert!(is_running);
        assert!(
            matches!(ended, Err(StorageError::InUseByAgent { process_id }) if process_id == id)
        );
    }
}
