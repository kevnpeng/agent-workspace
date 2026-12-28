use agent_core::{Project, SessionId, SessionSummary};
use gpui_kit::SharedString;
use session_model::Activity;
use std::{
    cmp::Reverse,
    collections::HashMap,
    iter,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

pub struct SessionList {
    sessions: Vec<SessionSummary>,
}

pub enum Row<'a> {
    Project(&'a Project),
    Session(&'a SessionSummary),
}

impl SessionList {
    pub fn new(sessions: Vec<SessionSummary>) -> Self {
        let mut list = Self { sessions };
        list.sort();
        list
    }

    pub fn update(&mut self, newer: SessionSummary) -> bool {
        match self.sessions.iter_mut().find(|it| it.id == newer.id) {
            Some(listed) if *listed == newer => return false,
            Some(listed) => *listed = newer,
            None => self.sessions.push(newer),
        }
        self.sort();
        true
    }

    pub fn find(&self, id: SessionId) -> Option<&SessionSummary> {
        self.sessions.iter().find(|session| session.id == id)
    }

    pub fn needs_user_besides(&self, shown: Option<SessionId>) -> bool {
        self.sessions
            .iter()
            .any(|session| Some(session.id) != shown && session.activity.needs_user())
    }

    pub fn after(&self, shown: Option<SessionId>) -> Option<SessionId> {
        self.neighbour(shown, |position, count| (position + 1) % count)
    }

    pub fn before(&self, shown: Option<SessionId>) -> Option<SessionId> {
        self.neighbour(shown, |position, count| (position + count - 1) % count)
    }

    pub fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        self.projects().flat_map(|sessions| {
            let project = iter::once(Row::Project(&sessions[0].worktree.project));
            project.chain(sessions.iter().map(Row::Session))
        })
    }

    pub fn row_of(&self, id: SessionId) -> Option<usize> {
        self.rows().position(|row| match row {
            Row::Project(_) => false,
            Row::Session(session) => session.id == id,
        })
    }

    pub fn label(&self, project: &Project) -> SharedString {
        let folder = project.folder();
        let others = || {
            let folders = self
                .projects()
                .map(|sessions| sessions[0].worktree.project.folder());
            folders.filter(|other| *other != folder)
        };
        let label = (1..folder.iter().count())
            .map(|length| (length, end_of(folder, length)))
            .find(|(length, label)| others().all(|other| end_of(other, *length) != *label));
        let label = label.map_or(folder.into(), |(_, label)| label);
        label.to_string_lossy().into_owned().into()
    }

    fn neighbour(
        &self,
        shown: Option<SessionId>,
        step: impl Fn(usize, usize) -> usize,
    ) -> Option<SessionId> {
        let position = |id| self.sessions.iter().position(|it| it.id == id);
        let next = match shown.and_then(position) {
            Some(position) => step(position, self.sessions.len()),
            None => 0,
        };
        self.sessions.get(next).map(|session| session.id)
    }

    fn projects(&self) -> impl Iterator<Item = &[SessionSummary]> {
        self.sessions
            .chunk_by(|a, b| a.worktree.project == b.worktree.project)
    }

    fn sort(&mut self) {
        let mut latest_in_project = HashMap::new();
        for session in &self.sessions {
            let latest = latest_in_project
                .entry(session.worktree.project.clone())
                .or_insert(session.last_message);
            *latest = session.last_message.max(*latest);
        }
        self.sessions.sort_by_cached_key(|session| {
            let project = &session.worktree.project;
            (
                Reverse(latest_in_project[project]),
                project.clone(),
                Reverse((session.last_message, session.id)),
            )
        });
    }
}

pub fn status(session: &SessionSummary) -> SharedString {
    match session.activity {
        Activity::NeedsApproval => "approve".into(),
        Activity::NeedsReview => "review".into(),
        Activity::Working => "working".into(),
        Activity::Failed { .. } => "failed".into(),
        Activity::Quiet => {
            let since = SystemTime::now().duration_since(session.last_message);
            how_long(since.unwrap_or_default())
        }
    }
}

fn end_of(folder: &Path, length: usize) -> PathBuf {
    let hidden = folder.iter().count().saturating_sub(length);
    folder.iter().skip(hidden).collect()
}

fn how_long(time: Duration) -> SharedString {
    let (amount, unit) = match time.as_secs() {
        0..MINUTE => return "now".into(),
        seconds @ MINUTE..HOUR => return format!("{} min", seconds / MINUTE).into(),
        seconds @ HOUR..DAY => (seconds / HOUR, "hour"),
        seconds => (seconds / DAY, "day"),
    };
    let plural = if amount == 1 { "" } else { "s" };
    format!("{amount} {unit}{plural}").into()
}

#[cfg(test)]
mod tests;
