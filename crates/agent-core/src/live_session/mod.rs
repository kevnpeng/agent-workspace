mod older_entries;
mod preparation;

use crate::{
    Notice,
    git::{GitError, SetupProblem, Stop, Worktree},
    storage::{SessionId, SessionSummary, Storage},
};
use older_entries::OlderEntries;
use providers::{Agent, Events, Launch, Provider};
use session_model::{Answer, Event, Outcome, SavedSession, Session, StartedBy};
use std::{
    future::Future,
    mem,
    rc::Rc,
    sync::Arc,
    time::{Duration, SystemTime},
};

pub use preparation::{Preparation, Prepared};

const RESTS_AFTER: Duration = Duration::from_secs(2 * 60);

pub struct LiveSession {
    provider: Rc<Provider>,
    storage: Storage,
    id: SessionId,
    worktree: Worktree,
    title: Arc<str>,
    last_message: SystemTime,
    state: Session,
    worker: Worker,
    older: OlderEntries,
    setup_notices: Vec<Notice>,
}

enum Worker {
    Resting,
    Preparing { request: Arc<str>, stop: Stop },
    Agent(Agent),
}

pub enum Sent {
    ToTheRunningAgent,
    ToANewAgent(Events),
    OncePrepared(Preparation),
}

pub enum Began {
    Working(Events),
    Nothing(Changed),
}

pub struct Changed {
    pub entries_before: usize,
    pub first_entry: usize,
    pub new_entries: usize,
    pub undelivered: Option<Arc<str>>,
}

impl LiveSession {
    pub fn start(
        provider: Rc<Provider>,
        storage: Storage,
        worktree: Worktree,
        request: Arc<str>,
    ) -> (Self, Preparation) {
        let mut session = Self {
            id: storage.new_session(),
            provider,
            storage,
            worktree,
            title: SessionSummary::title_for(&request),
            last_message: SystemTime::now(),
            state: Session::start(request.clone()),
            worker: Worker::Resting,
            older: OlderEntries::NotLoading,
            setup_notices: Vec::new(),
        };
        let preparation = session.prepare(request);
        (session, preparation)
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
            worktree: summary.worktree,
            title: summary.title,
            last_message: summary.last_message,
            state: Session::restore(saved),
            worker: Worker::Resting,
            older: OlderEntries::NotLoading,
            setup_notices: Vec::new(),
        }
    }

    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn worktree(&self) -> &Worktree {
        &self.worktree
    }

    pub fn title(&self) -> &Arc<str> {
        &self.title
    }

    pub fn state(&self) -> &Session {
        &self.state
    }

    pub fn agent_name(&self) -> &'static str {
        self.provider.name()
    }

    pub fn summary(&self) -> SessionSummary {
        SessionSummary {
            id: self.id,
            worktree: self.worktree.clone(),
            title: self.title.clone(),
            last_message: self.last_message,
            activity: self.state.activity(),
        }
    }

    pub fn setup_notices(&self) -> &[Notice] {
        &self.setup_notices
    }

    pub fn dismiss_setup_notice(&mut self, index: usize) {
        if index < self.setup_notices.len() {
            self.setup_notices.remove(index);
        }
    }

    pub fn is_resting(&self) -> bool {
        matches!(self.worker, Worker::Resting)
    }

    pub fn rests_after(&self) -> Option<Duration> {
        (!self.is_resting() && self.state.is_idle()).then_some(RESTS_AFTER)
    }

    pub fn can_be_reloaded(&self) -> bool {
        self.is_resting()
            && self.setup_notices.is_empty()
            && self.state.allowed().is_empty()
            && self.storage.has_written(self.id)
    }

    pub fn send(&mut self, request: &str) -> Option<Sent> {
        let request: Arc<str> = request.trim().into();
        if request.is_empty() {
            return None;
        }
        let sent = match &self.worker {
            Worker::Preparing { .. } => return None,
            Worker::Agent(agent) => {
                let line = agent.free_line()?;
                self.state.send(request.clone()).ok()?;
                line.send(request);
                Sent::ToTheRunningAgent
            }
            Worker::Resting => {
                self.state.send(request.clone()).ok()?;
                if self.has_worked_in_its_worktree() {
                    Sent::ToANewAgent(self.start_agent(request))
                } else {
                    Sent::OncePrepared(self.prepare(request))
                }
            }
        };
        self.last_message = SystemTime::now();
        self.setup_notices.clear();
        Some(sent)
    }

    pub fn finish_preparing(&mut self, Prepared(made): Prepared) -> Began {
        let Worker::Preparing { request, .. } = &self.worker else {
            return Began::Nothing(self.receive(Vec::new()));
        };
        let request = request.clone();
        self.worker = Worker::Resting;
        let why_not = match made {
            Ok(problems) => {
                self.setup_notices = problems.iter().map(SetupProblem::notice).collect();
                return Began::Working(self.start_agent(request));
            }
            Err(GitError::Stopped) => Event::TurnEnded {
                started_by: StartedBy::User,
                outcome: Outcome::Stopped,
            },
            Err(error) => Event::AgentStopped {
                reason: format!("Marimba couldn't set up a worktree for this session. {error}")
                    .into(),
            },
        };
        Began::Nothing(self.receive(vec![why_not]))
    }

    pub fn take_undelivered(&mut self) -> Option<Arc<str>> {
        self.state.take_undelivered()
    }

    pub fn receive(&mut self, news: Vec<Event>) -> Changed {
        if news.iter().any(Event::ends_the_agent) {
            self.worker = Worker::Resting;
        }
        let entries_before = self.state.entries().len();
        let first_entry = news
            .into_iter()
            .map(|event| self.state.apply(event))
            .fold(entries_before, usize::min);
        Changed {
            entries_before,
            first_entry,
            new_entries: self.state.entries().len() - entries_before,
            undelivered: self.state.take_undelivered(),
        }
    }

    pub fn answer(&mut self, approval: &str, answer: Answer) -> bool {
        let Worker::Agent(agent) = &self.worker else {
            return false;
        };
        let Some(line) = agent.free_line() else {
            return false;
        };
        let Some(approval) = self.state.answer(approval, answer) else {
            return false;
        };
        line.answer(approval, answer);
        true
    }

    pub fn stop_turn(&self) {
        match &self.worker {
            Worker::Agent(agent) if self.state.is_in_a_turn() => agent.stop_turn(),
            Worker::Preparing { stop, .. } => stop.ask(),
            Worker::Agent(_) | Worker::Resting => {}
        }
    }

    pub fn mark_reviewed(&mut self) {
        self.state.mark_reviewed();
    }

    pub fn rest(&mut self) {
        if self.state.is_idle() {
            self.worker = Worker::Resting;
        }
    }

    pub fn close(&mut self) -> impl Future<Output = ()> + use<> {
        self.state.close();
        let stopping = match mem::replace(&mut self.worker, Worker::Resting) {
            Worker::Agent(agent) => Some(agent.stop()),
            Worker::Preparing { stop, .. } => {
                stop.ask();
                None
            }
            Worker::Resting => None,
        };
        self.save();
        async move {
            if let Some(stopping) = stopping {
                stopping.await;
            }
        }
    }

    pub fn save(&mut self) {
        if let Some(unsaved) = self.state.take_unsaved() {
            self.storage
                .change_session(self.id, self.worktree.clone(), self.last_message, unsaved);
        }
    }

    fn has_worked_in_its_worktree(&self) -> bool {
        self.state.resume_from().is_some()
    }

    fn prepare(&mut self, request: Arc<str>) -> Preparation {
        let stop = Stop::default();
        self.worker = Worker::Preparing {
            request,
            stop: stop.clone(),
        };
        Preparation {
            worktree: self.worktree.clone(),
            stop,
        }
    }

    fn start_agent(&mut self, request: Arc<str>) -> Events {
        let launch = Launch {
            folder: self.worktree.folder.to_path_buf(),
            resume_from: self.state.resume_from().cloned(),
            allowed: self.state.allowed().to_vec(),
        };
        let (agent, events) = self.provider.start(launch, request);
        self.worker = Worker::Agent(agent);
        events
    }
}
