#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    NeedsApproval,
    Working,
    NeedsReview,
    Failed { needs_review: bool },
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
    pub fn once_reopened(self, ended_in_failure: bool) -> Activity {
        match self {
            Self::Working => Activity::NeedsReview,
            Self::NeedsReview if ended_in_failure => Activity::Failed { needs_review: true },
            Self::NeedsReview => Activity::NeedsReview,
            Self::Quiet if ended_in_failure => Activity::Failed {
                needs_review: false,
            },
            Self::Quiet => Activity::Quiet,
        }
    }
}

impl Activity {
    pub fn needs_user(self) -> bool {
        match self {
            Self::NeedsApproval | Self::NeedsReview => true,
            Self::Failed { needs_review } => needs_review,
            Self::Working | Self::Quiet => false,
        }
    }
}
