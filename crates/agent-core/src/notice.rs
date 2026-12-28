use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub headline: Arc<str>,
    pub details: Vec<Arc<str>>,
}
