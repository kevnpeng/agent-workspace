use crate::{
    approval::{Answer, Approval},
    entry::{Entry, Look},
    event::{Event, Outcome, StartedBy},
    step::{Action, Step, StepResult, StepState},
};
use alloc::{borrow::ToOwned, string::String, sync::Arc, vec::Vec};
use core::mem;

#[derive(Debug)]
pub struct Session {
    entries: Vec<Entry>,
    requests: usize,
    open_steps: Vec<OpenStep>,
    missed_steps: Vec<OpenStep>,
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
struct OpenStep {
    id: Arc<str>,
    entry: usize,
    ends: Ends,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ends {
    WithinTheTurn,
    InTheBackground,
}

impl Session {
    pub fn start(request: Arc<str>) -> Self {
        let mut session = Self {
            entries: Vec::new(),
            requests: 0,
            open_steps: Vec::new(),
            missed_steps: Vec::new(),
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
                self.settle()
            }
            Event::Writing(text) => self.write(text),
            Event::Replied(text) => self.reply(text),
            Event::Failed(reason) => self.settle_and_push(Entry::Failure(reason)),
            Event::StepStarted { id, action } => self.start_step(id, action),
            Event::StepEnded { id, result } => {
                self.drop_approvals_for(&id);
                self.end_step(&id, &result)
            }
            Event::StepMovedToBackground { id } => self.move_to_background(&id),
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
                self.end_open_steps(|_| true, &StepResult::Stopped)
                    .min(settled)
            }
        }
    }

    pub fn answer(&mut self, approval: &str, answer: Answer) -> Option<Approval> {
        let approval = self.take_approval(approval)?;
        match answer {
            Answer::Deny => self.end_step(&approval.step, &StepResult::Denied),
            Answer::AllowOnce | Answer::AllowForSession => {
                self.change_step(&approval.step, StepState::Running)
            }
        };
        Some(approval)
    }

    pub fn approvals(&self) -> &[Approval] {
        &self.approvals
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn is_in_a_turn(&self) -> bool {
        match self.status {
            Status::Answering | Status::FollowingUp => true,
            Status::Ready | Status::Ended { .. } => false,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    fn ask(&mut self, request: Arc<str>) {
        self.requests += 1;
        self.settle_and_push(Entry::Request {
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
        if self.open_steps.iter().any(|step| step.id == id) {
            return self.entries.len();
        }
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
        self.open_steps.push(OpenStep {
            id,
            entry,
            ends: Ends::WithinTheTurn,
        });
        entry.min(settled)
    }

    fn end_step(&mut self, id: &Arc<str>, result: &StepResult) -> usize {
        let Some(step) =
            take(&mut self.open_steps, id).or_else(|| take(&mut self.missed_steps, id))
        else {
            return self.entries.len();
        };
        let entry = step.entry;
        self.change_entry(entry, id, StepState::Ended(result.clone()));
        if *result == StepResult::Unknown {
            self.missed_steps.push(step);
        }
        entry
    }

    fn move_to_background(&mut self, id: &Arc<str>) -> usize {
        if let Some(step) = self.open_steps.iter_mut().find(|step| step.id == *id) {
            step.ends = Ends::InTheBackground;
        }
        self.drop_approvals_for(id);
        self.change_step(id, StepState::Running)
    }

    fn drop_approvals_for(&mut self, step: &Arc<str>) {
        self.approvals.retain(|approval| approval.step != *step);
    }

    fn change_step(&mut self, id: &Arc<str>, state: StepState) -> usize {
        match self.open_steps.iter().find(|step| step.id == *id) {
            Some(step) => {
                let entry = step.entry;
                self.change_entry(entry, id, state);
                entry
            }
            None => self.entries.len(),
        }
    }

    fn end_turn(&mut self, started_by: StartedBy, outcome: Outcome) -> usize {
        let first_ended = self.end_open_steps(
            |step| step.ends == Ends::WithinTheTurn,
            &StepResult::Unknown,
        );
        let first_changed = match outcome {
            Outcome::Finished => self.settle(),
            Outcome::Stopped => self.settle_and_push(Entry::Stopped),
            Outcome::Failed(reason) => self.settle_and_push(Entry::Failure(reason)),
        };
        let still_unanswered = self.status == Status::Answering && started_by == StartedBy::Agent;
        if !still_unanswered {
            self.status = Status::Ready;
        }
        first_changed.min(first_ended)
    }

    fn take_approval(&mut self, id: &str) -> Option<Approval> {
        let position = self
            .approvals
            .iter()
            .position(|approval| *approval.id == *id)?;
        Some(self.approvals.remove(position))
    }

    fn end_open_steps(
        &mut self,
        should_end: impl Fn(&OpenStep) -> bool,
        result: &StepResult,
    ) -> usize {
        let ending: Vec<_> = self
            .open_steps
            .iter()
            .filter(|step| should_end(step))
            .map(|step| step.id.clone())
            .collect();
        ending
            .iter()
            .map(|step| {
                self.drop_approvals_for(step);
                self.end_step(step, result)
            })
            .min()
            .unwrap_or(self.entries.len())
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

fn take(steps: &mut Vec<OpenStep>, id: &str) -> Option<OpenStep> {
    let position = steps.iter().position(|step| *step.id == *id)?;
    Some(steps.remove(position))
}
