use crate::outbox::Outbox;
use session_model::Event;
use std::{future::Future, sync::Arc};
use tokio::{
    sync::mpsc::{self, error::TrySendError},
    task::JoinHandle,
};

pub struct Agent {
    requests: mpsc::Sender<Arc<str>>,
    process: JoinHandle<()>,
}

pub struct Events(mpsc::Receiver<Vec<Event>>);

pub(crate) fn connect(
    run: impl FnOnce(mpsc::Receiver<Arc<str>>, Outbox) -> JoinHandle<()>,
) -> (Agent, Events) {
    let (requests, unsent_requests) = mpsc::channel(1);
    let (outbox, events) = Outbox::new();
    let process = run(unsent_requests, outbox);
    (Agent { requests, process }, Events(events))
}

impl Agent {
    pub fn send(&self, request: Arc<str>) {
        match self.requests.try_send(request) {
            Ok(()) | Err(TrySendError::Closed(_)) => {}
            Err(TrySendError::Full(_)) => {
                unreachable!("a session waits for an answer before it sends again")
            }
        }
    }

    pub fn stop(self) -> impl Future<Output = ()> + use<> {
        drop(self.requests);
        async {
            self.process.await.ok();
        }
    }
}

impl Events {
    pub async fn next(&mut self) -> Option<Vec<Event>> {
        self.0.recv().await
    }
}
