mod history;

use crate::storage::{SessionId, SessionSummary, Storage};
use history::OlderEntries;
use providers::{Agent, Events, Launch, Provider};
use session_model::{AgentProcess, Answer, Event, SavedSession, Session};
use std::{
    future::Future,
    path::Path,
    rc::Rc,
    sync::Arc,
    time::{Duration, SystemTime},
};

const RESTS_AFTER: Duration = Duration::from_secs(2 * 60);

pub struct LiveSession {
    provider: Rc<Provider>,
    storage: Storage,
    id: SessionId,
    folder: Arc<Path>,
    started: Option<Started>,
    state: Session,
    agent: Option<Agent>,
    older: OlderEntries,
}

pub enum Sent {
    ToTheRunningAgent,
    ToANewAgent(Events),
}

pub struct Changed {
    pub first_entry: usize,
    pub undelivered: Option<Arc<str>>,
}

struct Started {
    title: Arc<str>,
    last_message: SystemTime,
}

impl LiveSession {
    pub fn new(provider: Rc<Provider>, storage: Storage, folder: Arc<Path>) -> Self {
        Self {
            id: storage.new_session(),
            provider,
            storage,
            folder,
            started: None,
            state: Session::default(),
            agent: None,
            older: OlderEntries::NotLoading,
        }
    }

    pub fn restore(
        provider: Rc<Provider>,
        storage: Storage,
        summary: SessionSummary,
        saved: SavedSession,
    ) -> Self {
        Self {
            provider,
            storage,
            id: summary.id,
            folder: summary.folder,
            started: Some(Started {
                title: summary.title,
                last_message: summary.last_message,
            }),
            state: Session::restore(saved),
            agent: None,
            older: OlderEntries::NotLoading,
        }
    }

    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn folder(&self) -> &Arc<Path> {
        &self.folder
    }

    pub fn state(&self) -> &Session {
        &self.state
    }

    pub fn agent_name(&self) -> &'static str {
        self.provider.name()
    }

    pub fn summary(&self) -> Option<SessionSummary> {
        let started = self.started.as_ref()?;
        Some(SessionSummary {
            id: self.id,
            folder: self.folder.clone(),
            title: started.title.clone(),
            last_message: started.last_message,
            activity: self.state.activity(),
        })
    }

    pub fn has_started(&self) -> bool {
        self.started.is_some()
    }

    pub fn has_an_agent(&self) -> bool {
        self.agent.is_some()
    }

    pub fn rests_after(&self) -> Option<Duration> {
        (self.has_an_agent() && self.state.is_idle()).then_some(RESTS_AFTER)
    }

    pub fn can_be_reloaded(&self) -> bool {
        !self.has_an_agent() && self.state.allowed().is_empty() && self.storage.has_written(self.id)
    }

    pub fn move_to(&mut self, folder: Arc<Path>) {
        self.folder = folder;
    }

    pub fn send(&mut self, request: &str) -> Option<Sent> {
        let request: Arc<str> = request.trim().into();
        if request.is_empty() {
            return None;
        }
        let title = match &self.started {
            Some(started) => started.title.clone(),
            None => SessionSummary::title_for(&request),
        };
        let sent = if let Some(agent) = &self.agent {
            let line = agent.free_line()?;
            self.state.send(request.clone()).ok()?;
            line.send(request);
            Sent::ToTheRunningAgent
        } else {
            self.state.send(request.clone()).ok()?;
            Sent::ToANewAgent(self.start_agent(request))
        };
        self.started = Some(Started {
            title,
            last_message: SystemTime::now(),
        });
        self.hand_over_changes();
        Some(sent)
    }

    pub fn agent_started(&mut self, process: AgentProcess) {
        self.state.agent_started(process);
        self.hand_over_changes();
    }

    pub fn receive(&mut self, news: Vec<Event>) -> Changed {
        if news.iter().any(Event::ends_the_agent) {
            self.agent = None;
        }
        let entries_before = self.state.entries().len();
        let first_entry = news
            .into_iter()
            .map(|event| self.state.apply(event))
            .fold(entries_before, usize::min);
        let undelivered = self.state.take_undelivered();
        self.hand_over_changes();
        Changed {
            first_entry,
            undelivered,
        }
    }

    pub fn answer(&mut self, approval: &str, answer: Answer) -> bool {
        let Some(line) = self.agent.as_ref().and_then(Agent::free_line) else {
            return false;
        };
        let Some(approval) = self.state.answer(approval, answer) else {
            return false;
        };
        line.answer(approval, answer);
        self.hand_over_changes();
        true
    }

    pub fn stop_turn(&self) {
        if let Some(agent) = &self.agent
            && self.state.is_in_a_turn()
        {
            agent.stop_turn();
        }
    }

    pub fn mark_reviewed(&mut self) {
        self.state.mark_reviewed();
        self.hand_over_changes();
    }

    pub fn rest(&mut self) {
        self.agent = None;
    }

    pub fn close(&mut self) -> impl Future<Output = ()> + use<> {
        self.state.close();
        let stopping = self.agent.take().map(Agent::stop);
        self.hand_over_changes();
        async move {
            if let Some(stopping) = stopping {
                stopping.await;
            }
        }
    }

    fn start_agent(&mut self, request: Arc<str>) -> Events {
        let launch = Launch {
            folder: self.folder.to_path_buf(),
            resume_from: self.state.resume_from().cloned(),
            allowed: self.state.allowed().to_vec(),
        };
        let (agent, events) = self.provider.start(launch, request);
        self.agent = Some(agent);
        events
    }

    fn hand_over_changes(&mut self) {
        let Some(started) = &self.started else {
            return;
        };
        if let Some(unsaved) = self.state.take_unsaved() {
            self.storage.change_session(
                self.id,
                self.folder.clone(),
                started.last_message,
                unsaved,
            );
        }
    }
}
