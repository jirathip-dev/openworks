/// Why a notification is a person's: a seat they work in, a note naming them, a decision waiting on them or a clash on a job they plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotificationKind {
    Assigned,
    Mentioned,
    Waiting,
    Clash,
}

impl NotificationKind {
    /// The kind as it is stored and read.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Assigned => "assigned",
            Self::Mentioned => "mentioned",
            Self::Waiting => "waiting",
            Self::Clash => "clash",
        }
    }

    /// Why the item is its recipient's, as the notification says it.
    pub const fn why(self) -> &'static str {
        match self {
            Self::Assigned => "you work in this seat",
            Self::Mentioned => "a note names you",
            Self::Waiting => "you can decide it",
            Self::Clash => "you plan this job",
        }
    }
}
