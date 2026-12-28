use crate::{
    activity::{Activity, SavedActivity},
    approval::{Answer, Approval, Grant},
    entry::{Entry, Look},
    event::{Event, Outcome, StartedBy},
    history::History,
    open_steps::OpenSteps,
    saved::{AgentProcess, Progress, SavedSession, Unsaved},
    step::{Action, Step, StepResult, StepState, Target},
};
use alloc::{sync::Arc, vec::Vec};

#[derive(Debug)]
pub struct Session {
    history: History,
    requests: usize,
    undelivered: Option<Arc<str>>,
    steps: OpenSteps,
    background_tasks: usize,
    approvals: Vec<Approval>,
    allowed: Vec<Grant>,
    resume_from: Option<Arc<str>>,
    agent: Option<AgentProcess>,
    status: Status,
    needs_review: bool,
    saved_progress: Progress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Answering,
    FollowingUp,
    Ready,
}

impl Default for Session {
    fn default() -> Self {
        Self::restore(SavedSession::default())
    }
}

impl Session {
    pub fn start(request: Arc<str>) -> Self {
        let mut session = Self::default();
        session.ask(request);
        session
    }

    pub fn restore(saved: SavedSession) -> Self {
        let undelivered = saved.never_delivered().cloned();
        let mut session = Self {
            history: History::restore(saved.first_loaded, saved.latest),
            requests: saved.requests,
            undelivered,
            steps: OpenSteps::default(),
            background_tasks: 0,
            approvals: Vec::new(),
            allowed: Vec::new(),
            resume_from: saved.progress.resume_from.clone(),
            agent: saved.progress.agent,
            status: Status::Ready,
            needs_review: match saved.progress.activity {
                SavedActivity::Working | SavedActivity::NeedsReview => true,
                SavedActivity::Quiet => false,
            },
            saved_progress: saved.progress,
        };
        if session.saved_progress.activity == SavedActivity::Working {
            session.history.push(match session.agent {
                Some(_) => Entry::CutOff,
                None => Entry::Stopped,
            });
        }
        session
    }

    pub fn send(&mut self, request: Arc<str>) -> Result<(), Arc<str>> {
        if self.is_in_a_turn() {
            Err(request)
        } else {
            self.ask(request);
            Ok(())
        }
    }

    pub fn apply(&mut self, event: Event) -> usize {
        let first_changed = match event {
            Event::AgentStarted(process) => {
                self.agent = Some(process);
                self.history.end()
            }
            Event::CanResume { from } => {
                self.resume_from = Some(from);
                self.history.end()
            }
            Event::BackgroundTasks { running } => {
                self.background_tasks = running;
                self.history.end()
            }
            Event::TurnStarted => {
                self.undelivered = None;
                if self.status == Status::Ready {
                    self.status = Status::FollowingUp;
                }
                self.history.settle()
            }
            Event::Writing(text) => self.history.write(&text),
            Event::Replied(text) => self.history.reply(text),
            Event::Blocked(reason) => self.history.settle_and_push(Entry::Blocked(reason)),
            Event::Failed(reason) => self.history.settle_and_push(Entry::Failure(reason)),
            Event::StepStarted { id, action } => self.start_step(id, action),
            Event::StepEnded { id, result } => {
                self.drop_approvals_for(&id);
                self.end_step(&id, &result)
            }
            Event::StepMovedToBackground { id } => {
                self.steps.move_to_background(&id);
                self.drop_approvals_for(&id);
                self.change_step(&id, StepState::Running)
            }
            Event::ApprovalRequested(approval) => {
                let first_changed = self.change_step(&approval.step, StepState::Waiting);
                self.approvals.push(approval);
                first_changed
            }
            Event::ApprovalWithdrawn { id } => match self.take_approval(&id) {
                Some(approval) => self.change_step(&approval.step, StepState::Running),
                None => self.history.end(),
            },
            Event::MemoryChanged(change) => {
                self.history.settle_and_push(Entry::MemoryChange(change))
            }
            Event::TurnEnded {
                started_by,
                outcome,
            } => self.end_turn(started_by, outcome),
            Event::ConversationLost { reason } => {
                self.resume_from = None;
                self.lose_the_agent(reason)
            }
            Event::AgentStopped { reason } => self.lose_the_agent(reason),
        };
        first_changed - self.first_loaded()
    }

    pub fn answer(&mut self, approval: &str, answer: Answer) -> Option<Approval> {
        let approval = self.take_approval(approval)?;
        match answer {
            Answer::Deny => self.end_step(&approval.step, &StepResult::Denied),
            Answer::AllowOnce => self.change_step(&approval.step, StepState::Running),
            Answer::AllowForSession => {
                self.allow(&approval.for_session);
                self.change_step(&approval.step, StepState::Running)
            }
        };
        Some(approval)
    }

    pub fn close(&mut self) {
        let was_in_a_turn = self.is_in_a_turn();
        self.stop_everything();
        if was_in_a_turn {
            self.history.push(Entry::Stopped);
        }
    }

    pub fn mark_reviewed(&mut self) {
        self.needs_review = false;
    }

    pub fn take_undelivered(&mut self) -> Option<Arc<str>> {
        if self.is_in_a_turn() {
            None
        } else {
            self.undelivered.take()
        }
    }

    pub fn take_unsaved(&mut self) -> Option<Unsaved> {
        let entries = self.history.take_unsaved();
        let progress = Progress {
            resume_from: self.resume_from.clone(),
            activity: self.activity_to_save(),
            agent: self.agent,
        };
        if entries.is_empty() && progress == self.saved_progress {
            return None;
        }
        self.saved_progress = progress.clone();
        Some(Unsaved { progress, entries })
    }

    pub fn add_older(&mut self, older: Vec<Entry>) {
        self.history.add_older(older);
    }

    pub fn forget_all_but(&mut self, latest: usize) -> usize {
        let first_kept = self.history.end().saturating_sub(latest);
        let first_open = self.steps.first_entry().unwrap_or(first_kept);
        let forgotten = self.history.forget_before(first_kept.min(first_open));
        self.steps.forget_missed_before(self.first_loaded());
        forgotten
    }

    pub fn activity(&self) -> Activity {
        let needs_review = self.needs_review;
        if !self.approvals.is_empty() {
            Activity::NeedsApproval
        } else if self.is_in_a_turn() || self.only_works_in_the_background() {
            Activity::Working
        } else if let Some(Entry::Failure(_)) = self.entries().last() {
            Activity::Failed { needs_review }
        } else if needs_review {
            Activity::NeedsReview
        } else {
            Activity::Quiet
        }
    }

    pub fn is_idle(&self) -> bool {
        !self.is_in_a_turn()
            && self.steps.is_empty()
            && self.background_tasks == 0
            && self.approvals.is_empty()
    }

    pub fn is_in_a_turn(&self) -> bool {
        match self.status {
            Status::Answering | Status::FollowingUp => true,
            Status::Ready => false,
        }
    }

    pub fn approvals(&self) -> &[Approval] {
        &self.approvals
    }

    pub fn allowed(&self) -> &[Grant] {
        &self.allowed
    }

    pub fn resume_from(&self) -> Option<&Arc<str>> {
        self.resume_from.as_ref()
    }

    pub fn first_loaded(&self) -> usize {
        self.history.first_loaded()
    }

    pub fn entries(&self) -> &[Entry] {
        self.history.loaded()
    }

    fn only_works_in_the_background(&self) -> bool {
        !self.is_idle() && !self.needs_review
    }

    fn activity_to_save(&self) -> SavedActivity {
        if !self.is_idle() {
            SavedActivity::Working
        } else if self.needs_review {
            SavedActivity::NeedsReview
        } else {
            SavedActivity::Quiet
        }
    }

    fn ask(&mut self, request: Arc<str>) {
        self.requests += 1;
        self.undelivered = Some(request.clone());
        self.history.settle_and_push(Entry::Request {
            number: self.requests,
            text: request,
        });
        self.status = Status::Answering;
    }

    fn start_step(&mut self, id: Arc<str>, action: Action) -> usize {
        if self.steps.entry(&id).is_some() {
            return self.history.end();
        }
        let settled = self.history.settle();
        let entry = match action {
            Action::Look(target) => self.look_at(id.clone(), target),
            Action::Work(work) => self.history.push(Entry::Step(Step {
                work,
                state: StepState::Running,
            })),
        };
        self.steps.start(id, entry);
        entry.min(settled)
    }

    fn look_at(&mut self, step: Arc<str>, target: Target) -> usize {
        let last = self.history.end().checked_sub(1);
        if let Some(last) = last
            && let Some(Entry::Look(_)) = self.entries().last()
            && let Entry::Look(look) = self.history.change(last)
        {
            look.start(step, target);
            return last;
        }
        let mut look = Look::default();
        look.start(step, target);
        self.history.push(Entry::Look(look))
    }

    fn end_step(&mut self, id: &Arc<str>, result: &StepResult) -> usize {
        let Some(entry) = self.steps.end(id, result) else {
            return self.history.end();
        };
        let state = StepState::Ended(result.clone());
        self.history.change(entry).change_step(id, state);
        entry
    }

    fn change_step(&mut self, id: &Arc<str>, state: StepState) -> usize {
        let Some(entry) = self.steps.entry(id) else {
            return self.history.end();
        };
        self.history.change(entry).change_step(id, state);
        entry
    }

    fn end_steps(&mut self, ids: &[Arc<str>], result: &StepResult) -> usize {
        let first_changed = ids.iter().map(|id| {
            self.drop_approvals_for(id);
            self.end_step(id, result)
        });
        first_changed.min().unwrap_or(self.history.end())
    }

    fn end_turn(&mut self, started_by: StartedBy, outcome: Outcome) -> usize {
        let first_ended = self.end_steps(&self.steps.ids_within_the_turn(), &StepResult::Unknown);
        let first_changed = match outcome {
            Outcome::Finished => self.history.settle(),
            Outcome::Stopped => self.history.settle_and_push(Entry::Stopped),
            Outcome::Blocked => self.history.settle_and_push(Entry::Blocked(None)),
            Outcome::Failed(reason) => self.history.settle_and_push(Entry::Failure(reason)),
        };
        let still_unanswered = self.status == Status::Answering && started_by == StartedBy::Agent;
        if !still_unanswered {
            self.status = Status::Ready;
        }
        self.needs_review = true;
        first_changed.min(first_ended)
    }

    fn lose_the_agent(&mut self, reason: Arc<str>) -> usize {
        let lost_work = !self.is_idle();
        let first_changed = self.stop_everything();
        if lost_work {
            self.history.push(Entry::Failure(reason));
        }
        first_changed
    }

    fn stop_everything(&mut self) -> usize {
        self.needs_review |= !self.is_idle();
        let settled = self.history.settle();
        let first_ended = self.end_steps(&self.steps.ids(), &StepResult::Stopped);
        self.steps = OpenSteps::default();
        self.approvals.clear();
        self.background_tasks = 0;
        self.status = Status::Ready;
        first_ended.min(settled)
    }

    fn allow(&mut self, grants: &[Grant]) {
        for grant in grants {
            if !self.allowed.contains(grant) {
                self.allowed.push(grant.clone());
            }
        }
    }

    fn drop_approvals_for(&mut self, step: &Arc<str>) {
        self.approvals.retain(|approval| approval.step != *step);
    }

    fn take_approval(&mut self, id: &str) -> Option<Approval> {
        let position = self
            .approvals
            .iter()
            .position(|approval| *approval.id == *id)?;
        Some(self.approvals.remove(position))
    }
}
