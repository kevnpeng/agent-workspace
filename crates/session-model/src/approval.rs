use crate::step::Action;
use alloc::{sync::Arc, vec::Vec};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    pub id: Arc<str>,
    pub step: Arc<str>,
    pub asked_by: AskedBy,
    pub reason: Option<Arc<str>>,
    pub action: Action,
    pub change: Option<Change>,
    pub settings: Vec<Setting>,
    pub for_session: Vec<Grant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskedBy {
    Agent,
    Subagent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Replace {
        old: Arc<str>,
        new: Arc<str>,
        everywhere: bool,
    },
    Write(Arc<str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setting {
    OutsideTheSandbox,
    SkipsAnySandbox,
    InTheBackground,
    Other { name: Arc<str>, value: Arc<str> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Grant {
    ThisCommand(Arc<str>),
    Run(Arc<str>),
    Read(Arc<str>),
    Use {
        tool: Arc<str>,
        pattern: Option<Arc<str>>,
    },
    ChangeFiles,
    WorkIn(Arc<str>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Deny,
    AllowOnce,
    AllowForSession,
}
