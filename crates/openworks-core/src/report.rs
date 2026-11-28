/// Where a daily report is in its life; the report rules read only this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReportStatus {
    Draft,
    Submitted,
    Approved,
    Voided,
}

impl ReportStatus {
    /// Every status.
    pub const ALL: [Self; 4] = [Self::Draft, Self::Submitted, Self::Approved, Self::Voided];

    /// The status as it is stored and read.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Submitted => "submitted",
            Self::Approved => "approved",
            Self::Voided => "voided",
        }
    }

    /// The status with this name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.name() == name)
    }

    /// Where a step takes a report in this status, as the report statechart draws it; `None` refuses the step.
    pub const fn after(self, step: ReportStep) -> Option<Self> {
        match (self, step) {
            (Self::Draft, ReportStep::Edit) => Some(Self::Draft),
            (Self::Draft, ReportStep::Submit)
            | (Self::Submitted, ReportStep::Edit)
            | (Self::Approved, ReportStep::Reopen)
            | (Self::Voided, ReportStep::Restore) => Some(Self::Submitted),
            (Self::Submitted, ReportStep::Approve) => Some(Self::Approved),
            (Self::Submitted, ReportStep::Void) => Some(Self::Voided),
            _ => None,
        }
    }

    /// Whether a report in this status may be discarded, which deletes it.
    pub const fn discards(self) -> bool {
        matches!(self, Self::Draft)
    }
}

/// What can happen to a daily report short of discarding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReportStep {
    Edit,
    Submit,
    Approve,
    Reopen,
    Void,
    Restore,
}

impl ReportStep {
    /// The step as a refusal names it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Edit => "changed",
            Self::Submit => "submitted",
            Self::Approve => "approved",
            Self::Reopen => "reopened",
            Self::Void => "voided",
            Self::Restore => "restored",
        }
    }
}
