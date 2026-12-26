use crate::step::Action;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    pub id: Arc<str>,
    pub step: Arc<str>,
    pub action: Action,
    pub details: Option<Arc<str>>,
    pub for_session: Vec<Grant>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grant {
    Run(Arc<str>),
    Read(Arc<str>),
    Use {
        tool: Arc<str>,
        pattern: Option<Arc<str>>,
    },
    ChangeFiles,
    WorkIn(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Deny,
    AllowOnce,
    AllowForSession(Vec<Grant>),
}
