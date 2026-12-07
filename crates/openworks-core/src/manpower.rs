use crate::Id;

/// Where a manpower request is in its life; the request rules read only this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RequestStatus {
    Draft,
    Submitted,
    Approved,
    Declined,
    Withdrawn,
}

impl RequestStatus {
    /// Every status.
    pub const ALL: [Self; 5] = [
        Self::Draft,
        Self::Submitted,
        Self::Approved,
        Self::Declined,
        Self::Withdrawn,
    ];

    /// The status as it is stored and read.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Submitted => "submitted",
            Self::Approved => "approved",
            Self::Declined => "declined",
            Self::Withdrawn => "withdrawn",
        }
    }

    /// The status with this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.name() == name)
    }

    /// Where a step takes a request in this status, as the request statechart draws it; `None` refuses the step.
    pub const fn after(self, step: RequestStep) -> Option<Self> {
        match (self, step) {
            (Self::Draft, RequestStep::Edit) => Some(Self::Draft),
            (Self::Draft, RequestStep::Submit) | (Self::Submitted | Self::Declined, RequestStep::Edit) => {
                Some(Self::Submitted)
            }
            (Self::Submitted, RequestStep::Approve) => Some(Self::Approved),
            (Self::Submitted, RequestStep::Decline) => Some(Self::Declined),
            (Self::Submitted, RequestStep::Withdraw) => Some(Self::Withdrawn),
            _ => None,
        }
    }

    /// Whether a request in this status may be discarded, which deletes it.
    pub const fn discards(self) -> bool {
        matches!(self, Self::Draft)
    }
}

/// What can happen to a manpower request short of discarding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RequestStep {
    Edit,
    Submit,
    Approve,
    Decline,
    Withdraw,
}

impl RequestStep {
    /// Every step.
    pub const ALL: [Self; 5] = [Self::Edit, Self::Submit, Self::Approve, Self::Decline, Self::Withdraw];

    /// The step as a refusal names it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Edit => "changed",
            Self::Submit => "submitted",
            Self::Approve => "approved",
            Self::Decline => "declined",
            Self::Withdraw => "withdrawn",
        }
    }
}

/// Who a request line asks for: a number of open seats, at least one, or one named worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Anyone(u8),
    Worker(Id),
}

impl Asked {
    /// The worker of each seat the line becomes: none for each open head, or the one named.
    pub fn seats(&self) -> Vec<Option<&Id>> {
        match self {
            Self::Anyone(heads) => vec![None; usize::from(*heads)],
            Self::Worker(worker) => vec![Some(worker)],
        }
    }
}
