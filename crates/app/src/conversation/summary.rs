use super::Conversation;
use agent_core::{SessionId, SessionSummary};
use gpui_kit::SharedString;
use std::{path::Path, sync::Arc};

impl Conversation {
    pub fn id(&self) -> SessionId {
        self.id
    }

    pub fn folder(&self) -> &Arc<Path> {
        &self.folder
    }

    pub fn title(&self) -> SharedString {
        match &self.started {
            Some(started) => started.title.clone().into(),
            None => "New session".into(),
        }
    }

    pub fn has_started(&self) -> bool {
        self.started.is_some()
    }

    pub fn summary(&self) -> Option<SessionSummary> {
        let started = self.started.as_ref()?;
        Some(SessionSummary {
            id: self.id,
            folder: self.folder.clone(),
            title: started.title.clone(),
            last_message: started.last_message,
            activity: self.session.activity(),
        })
    }
}
