use crate::event::{Event, StartedBy};
use std::sync::Arc;

#[derive(Debug)]
pub struct Session {
    earlier_turns: Vec<Turn>,
    latest_turn: Turn,
    status: Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Answering,
    FollowingUp,
    Ready,
    Ended { reason: Arc<str> },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Turn {
    request: Arc<str>,
    entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Reply(Arc<str>),
    Failure(Arc<str>),
}

impl Session {
    pub fn start(request: Arc<str>) -> Self {
        Self {
            earlier_turns: Vec::new(),
            latest_turn: Turn::new(request),
            status: Status::Answering,
        }
    }

    pub fn send(&mut self, request: Arc<str>) -> Result<(), Arc<str>> {
        match self.status {
            Status::Ready => {
                let finished = std::mem::replace(&mut self.latest_turn, Turn::new(request));
                self.earlier_turns.push(finished);
                self.status = Status::Answering;
                Ok(())
            }
            Status::Answering | Status::FollowingUp | Status::Ended { .. } => Err(request),
        }
    }

    pub fn apply(&mut self, event: Event) {
        if let Status::Ended { .. } = self.status {
            return;
        }
        match event {
            Event::TurnStarted => {
                if self.status == Status::Ready {
                    self.status = Status::FollowingUp;
                }
            }
            Event::Replied(text) => self.latest_turn.entries.push(Entry::Reply(text)),
            Event::Failed(reason) => self.latest_turn.entries.push(Entry::Failure(reason)),
            Event::TurnEnded {
                started_by,
                outcome,
            } => {
                if let Err(reason) = outcome {
                    self.latest_turn.entries.push(Entry::Failure(reason));
                }
                let still_unanswered =
                    self.status == Status::Answering && started_by == StartedBy::Agent;
                if !still_unanswered {
                    self.status = Status::Ready;
                }
            }
            Event::SessionEnded { reason } => self.status = Status::Ended { reason },
        }
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn turn_count(&self) -> usize {
        self.earlier_turns.len() + 1
    }

    pub fn turn(&self, index: usize) -> Option<&Turn> {
        if index == self.earlier_turns.len() {
            Some(&self.latest_turn)
        } else {
            self.earlier_turns.get(index)
        }
    }
}

impl Turn {
    fn new(request: Arc<str>) -> Self {
        Self {
            request,
            entries: Vec::new(),
        }
    }

    pub fn request(&self) -> &Arc<str> {
        &self.request
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}
