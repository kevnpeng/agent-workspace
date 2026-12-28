use agent_core::{Layout, Opening, SessionSummary, Storage, StorageError};
use session_model::SavedSession;

pub struct LastTime {
    pub(super) storage: Storage,
    pub(super) sessions: Vec<SessionSummary>,
    pub(super) layout: Layout,
    pub(super) open: Option<(SessionSummary, Result<SavedSession, StorageError>)>,
}

impl LastTime {
    pub fn load(opening: Opening) -> Result<Self, StorageError> {
        let storage = opening.end_leftover_agents()?;
        let sessions = storage.sessions()?;
        let layout = storage.layout()?;
        let open = sessions
            .iter()
            .find(|session| Some(session.id) == layout.open_session)
            .map(|session| (session.clone(), storage.load(session.id)));
        Ok(Self {
            storage,
            sessions,
            layout,
            open,
        })
    }
}
