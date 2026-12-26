use crate::outbox::Outbox;
use session_model::{Answer, Event};
use std::{future::Future, sync::Arc};
use tokio::{sync::mpsc, task::JoinHandle};

const MOST_UNSENT: usize = 8;

pub struct Agent {
    instructions: mpsc::Sender<Instruction>,
    process: JoinHandle<()>,
}

pub struct Events(mpsc::Receiver<Vec<Event>>);

pub struct Line<'a>(mpsc::Permit<'a, Instruction>);

pub(crate) enum Instruction {
    Send(Arc<str>),
    Answer { approval: Arc<str>, answer: Answer },
    StopTurn,
}

pub(crate) fn connect(
    run: impl FnOnce(mpsc::Receiver<Instruction>, Outbox) -> JoinHandle<()>,
) -> (Agent, Events) {
    let (instructions, unsent) = mpsc::channel(MOST_UNSENT);
    let (outbox, events) = Outbox::new();
    let process = run(unsent, outbox);
    let agent = Agent {
        instructions,
        process,
    };
    (agent, Events(events))
}

impl Agent {
    pub fn free_line(&self) -> Option<Line<'_>> {
        self.instructions.try_reserve().ok().map(Line)
    }

    pub fn stop(self) -> impl Future<Output = ()> + use<> {
        drop(self.instructions);
        async {
            self.process.await.ok();
        }
    }
}

impl Line<'_> {
    pub fn send(self, request: Arc<str>) {
        self.0.send(Instruction::Send(request));
    }

    pub fn answer(self, approval: Arc<str>, answer: Answer) {
        self.0.send(Instruction::Answer { approval, answer });
    }

    pub fn stop_turn(self) {
        self.0.send(Instruction::StopTurn);
    }
}

impl Events {
    pub async fn next(&mut self) -> Option<Vec<Event>> {
        self.0.recv().await
    }
}
