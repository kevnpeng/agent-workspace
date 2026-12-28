use crate::outbox::Outbox;
use session_model::{Answer, Approval, Event};
use std::{future::Future, sync::Arc};
use tokio::{
    sync::{Notify, mpsc},
    task::JoinHandle,
};

const MOST_UNSENT: usize = 8;

pub struct Agent {
    instructions: mpsc::Sender<Instruction>,
    stop_turn: Arc<Notify>,
    running: JoinHandle<()>,
}

pub struct Events(mpsc::Receiver<Vec<Event>>);

pub struct Line<'a>(mpsc::Permit<'a, Instruction>);

pub(crate) enum Instruction {
    Send(Arc<str>),
    Answer { approval: Approval, answer: Answer },
}

pub(crate) struct Connection {
    pub instructions: mpsc::Receiver<Instruction>,
    pub stop_turn: Arc<Notify>,
    pub outbox: Outbox,
}

pub(crate) fn connect(
    request: Arc<str>,
    run: impl FnOnce(Connection) -> JoinHandle<()>,
) -> (Agent, Events) {
    let (instructions, unsent) = mpsc::channel(MOST_UNSENT);
    instructions
        .try_send(Instruction::Send(request))
        .expect("a new agent has nothing unsent");
    let (outbox, batches) = Outbox::new();
    let stop_turn = Arc::new(Notify::new());
    let running = run(Connection {
        instructions: unsent,
        stop_turn: stop_turn.clone(),
        outbox,
    });
    let agent = Agent {
        instructions,
        stop_turn,
        running,
    };
    (agent, Events(batches))
}

impl Agent {
    pub fn free_line(&self) -> Option<Line<'_>> {
        self.instructions.try_reserve().ok().map(Line)
    }

    pub fn stop_turn(&self) {
        self.stop_turn.notify_one();
    }

    pub fn stop(self) -> impl Future<Output = ()> + use<> {
        drop(self.instructions);
        async {
            self.running.await.ok();
        }
    }
}

impl Line<'_> {
    pub fn send(self, request: Arc<str>) {
        self.0.send(Instruction::Send(request));
    }

    pub fn answer(self, approval: Approval, answer: Answer) {
        self.0.send(Instruction::Answer { approval, answer });
    }
}

impl Events {
    pub async fn next(&mut self) -> Option<Vec<Event>> {
        self.0.recv().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::runtime::Builder;

    #[test]
    fn an_agent_that_stops_at_once_was_still_given_its_first_message() {
        let runtime = Builder::new_current_thread()
            .build()
            .expect("the runtime starts");
        let mut received = None;
        let (agent, _events) = connect("hello".into(), |mut connection| {
            received = connection.instructions.try_recv().ok();
            runtime.spawn(async {})
        });
        assert!(matches!(received, Some(Instruction::Send(request)) if *request == *"hello"));
        assert!(agent.free_line().is_none());
    }
}
