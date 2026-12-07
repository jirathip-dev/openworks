use crate::{Date, Window};

/// When a held document stops counting: never, or from its expiry day on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expiry {
    Never,
    On(Date),
}

/// How a worker stands on one document type for a job's days, seen on a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Standing {
    Valid,
    ExpiresDuring,
    ExpiresBefore,
    Expired,
    Missing,
}

impl Standing {
    /// The standing of what a worker holds of a type, if anything, on `today` for the job's `days`: expired from the expiry day on, red when that is on or before the job's first day, amber when it is on or before its last.
    pub fn of(held: Option<Expiry>, today: Date, days: Window) -> Self {
        match held {
            None => Self::Missing,
            Some(Expiry::On(day)) if day <= today => Self::Expired,
            Some(Expiry::On(day)) if day <= days.starts_on() => Self::ExpiresBefore,
            Some(Expiry::On(day)) if day <= days.ends_on() => Self::ExpiresDuring,
            Some(Expiry::Never | Expiry::On(_)) => Self::Valid,
        }
    }

    /// The standing as a read names it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::ExpiresDuring => "during",
            Self::ExpiresBefore => "before",
            Self::Expired => "expired",
            Self::Missing => "missing",
        }
    }
}

/// A seat's document chip: the worst standing of the types the seat needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chip {
    Valid,
    Expiring,
    NotValid,
}

impl Chip {
    /// The chip over a seat's standings: valid when it needs nothing.
    pub fn of(standings: impl IntoIterator<Item = Standing>) -> Self {
        match standings.into_iter().max() {
            None | Some(Standing::Valid) => Self::Valid,
            Some(Standing::ExpiresDuring) => Self::Expiring,
            Some(_) => Self::NotValid,
        }
    }

    /// The chip as a read names it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Expiring => "expiring",
            Self::NotValid => "not_valid",
        }
    }
}

/// A document number as lists show it: four dots, then its last 4 characters when it has more than 4.
pub fn masked(number: &str) -> String {
    let count = number.chars().count();
    let kept: String = number.chars().skip(count.saturating_sub(4)).collect();
    if count > 4 {
        format!("••••{kept}")
    } else {
        "••••".to_owned()
    }
}
