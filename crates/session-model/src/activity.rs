#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    NeedsApproval,
    Working,
    NeedsReview,
    Quiet,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SavedActivity {
    Working,
    NeedsReview,
    #[default]
    Quiet,
}

impl SavedActivity {
    pub fn once_reopened(self) -> Activity {
        match self {
            Self::Working | Self::NeedsReview => Activity::NeedsReview,
            Self::Quiet => Activity::Quiet,
        }
    }
}

impl Activity {
    pub fn needs_user(self) -> bool {
        match self {
            Self::NeedsApproval | Self::NeedsReview => true,
            Self::Working | Self::Quiet => false,
        }
    }
}
