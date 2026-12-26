use crate::{
    approval::{Answer, Approval},
    entry::{Entry, Look},
    event::{Event, Outcome, StartedBy},
    step::{Action, Step, StepResult, StepState},
};
use std::{mem, sync::Arc};

#[derive(Debug)]
pub struct Session {
    entries: Vec<Entry>,
    requests: usize,
    running_steps: Vec<RunningStep>,
    approvals: Vec<Approval>,
    status: Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Answering,
    FollowingUp,
    Ready,
    Ended { reason: Arc<str> },
}

#[derive(Debug)]
struct RunningStep {
    id: Arc<str>,
    entry: usize,
}

impl Session {
    pub fn start(request: Arc<str>) -> Self {
        let mut session = Self {
            entries: Vec::new(),
            requests: 0,
            running_steps: Vec::new(),
            approvals: Vec::new(),
            status: Status::Answering,
        };
        session.ask(request);
        session
    }

    pub fn send(&mut self, request: Arc<str>) -> Result<(), Arc<str>> {
        match self.status {
            Status::Ready => {
                self.ask(request);
                Ok(())
            }
            Status::Answering | Status::FollowingUp | Status::Ended { .. } => Err(request),
        }
    }

    pub fn apply(&mut self, event: Event) -> usize {
        if let Status::Ended { .. } = self.status {
            return self.entries.len();
        }
        match event {
            Event::TurnStarted => {
                if self.status == Status::Ready {
                    self.status = Status::FollowingUp;
                }
                self.entries.len()
            }
            Event::Writing(text) => self.write(text),
            Event::Replied(text) => self.reply(text),
            Event::Failed(reason) => self.settle_and_push(Entry::Failure(reason)),
            Event::StepStarted { id, action } => self.start_step(id, action),
            Event::StepEnded { id, result } => self.end_step(&id, result),
            Event::ApprovalRequested(approval) => {
                let first_changed = self.change_step(&approval.step, StepState::Waiting);
                self.approvals.push(approval);
                first_changed
            }
            Event::ApprovalWithdrawn { id } => match self.take_approval(&id) {
                Some(approval) => self.change_step(&approval.step, StepState::Running),
                None => self.entries.len(),
            },
            Event::MemoryChanged(change) => self.settle_and_push(Entry::MemoryChange(change)),
            Event::TurnEnded {
                started_by,
                outcome,
            } => self.end_turn(started_by, outcome),
            Event::SessionEnded { reason } => {
                let settled = self.settle();
                self.status = Status::Ended { reason };
                self.approvals.clear();
                self.stop_running_steps().min(settled)
            }
        }
    }

    pub fn answer(&mut self, approval: &str, answer: &Answer) -> bool {
        let Some(approval) = self.take_approval(approval) else {
            return false;
        };
        match answer {
            Answer::Deny => {}
            Answer::AllowOnce | Answer::AllowForSession(_) => {
                self.change_step(&approval.step, StepState::Running);
            }
        }
        true
    }

    pub fn approvals(&self) -> &[Approval] {
        &self.approvals
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    fn ask(&mut self, request: Arc<str>) {
        self.requests += 1;
        self.entries.push(Entry::Request {
            number: self.requests,
            text: request,
        });
        self.status = Status::Answering;
    }

    fn write(&mut self, text: String) -> usize {
        if let Some(Entry::Writing(written)) = self.entries.last_mut() {
            written.push_str(&text);
            self.entries.len() - 1
        } else if text.trim().is_empty() {
            self.entries.len()
        } else {
            self.push(Entry::Writing(text.trim_start().to_owned()))
        }
    }

    fn reply(&mut self, text: Arc<str>) -> usize {
        if let Some(entry @ Entry::Writing(_)) = self.entries.last_mut() {
            *entry = Entry::Reply(text);
            self.entries.len() - 1
        } else {
            self.push(Entry::Reply(text))
        }
    }

    fn start_step(&mut self, id: Arc<str>, action: Action) -> usize {
        let settled = self.settle();
        let entry = match action {
            Action::Look(target) => {
                if let Some(Entry::Look(look)) = self.entries.last_mut() {
                    look.start(id.clone(), target);
                    self.entries.len() - 1
                } else {
                    let mut look = Look::default();
                    look.start(id.clone(), target);
                    self.push(Entry::Look(look))
                }
            }
            Action::Work(work) => self.push(Entry::Step(Step {
                work,
                state: StepState::Running,
            })),
        };
        self.running_steps.push(RunningStep { id, entry });
        entry.min(settled)
    }

    fn end_step(&mut self, id: &Arc<str>, result: StepResult) -> usize {
        let entry = self.change_step(id, StepState::Ended(result));
        self.running_steps.retain(|step| step.id != *id);
        entry
    }

    fn change_step(&mut self, id: &Arc<str>, state: StepState) -> usize {
        match self.running_steps.iter().find(|step| step.id == *id) {
            Some(step) => {
                let entry = step.entry;
                self.change_entry(entry, id, state);
                entry
            }
            None => self.entries.len(),
        }
    }

    fn end_turn(&mut self, started_by: StartedBy, outcome: Outcome) -> usize {
        let first_changed = match outcome {
            Outcome::Finished => self.settle(),
            Outcome::Stopped => self.settle_and_push(Entry::Stopped),
            Outcome::Failed(reason) => self.settle_and_push(Entry::Failure(reason)),
        };
        let still_unanswered = self.status == Status::Answering && started_by == StartedBy::Agent;
        if !still_unanswered {
            self.status = Status::Ready;
        }
        first_changed
    }

    fn take_approval(&mut self, id: &str) -> Option<Approval> {
        let position = self
            .approvals
            .iter()
            .position(|approval| *approval.id == *id)?;
        Some(self.approvals.remove(position))
    }

    fn stop_running_steps(&mut self) -> usize {
        let running = mem::take(&mut self.running_steps);
        let first = running.iter().map(|step| step.entry).min();
        for step in running {
            self.change_entry(step.entry, &step.id, StepState::Ended(StepResult::Stopped));
        }
        first.unwrap_or(self.entries.len())
    }

    fn change_entry(&mut self, entry: usize, step: &Arc<str>, state: StepState) {
        match &mut self.entries[entry] {
            Entry::Look(look) => look.change(step, state),
            Entry::Step(step) => step.state = state,
            Entry::Request { .. }
            | Entry::Writing(_)
            | Entry::Reply(_)
            | Entry::MemoryChange(_)
            | Entry::Stopped
            | Entry::Failure(_) => {
                unreachable!("only a step or a look is recorded as running")
            }
        }
    }

    fn settle(&mut self) -> usize {
        if let Some(entry) = self.entries.last_mut()
            && let Entry::Writing(written) = entry
        {
            let written = mem::take(written);
            *entry = Entry::Reply(written.into());
            self.entries.len() - 1
        } else {
            self.entries.len()
        }
    }

    fn settle_and_push(&mut self, entry: Entry) -> usize {
        let settled = self.settle();
        self.push(entry);
        settled
    }

    fn push(&mut self, entry: Entry) -> usize {
        self.entries.push(entry);
        self.entries.len() - 1
    }
}
