use std::fmt;

use crate::{Date, Window};

/// When a task is planned, counted from a report's work day and never from the day it is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Planned {
    Tomorrow,
    In(i64),
    Late(i64),
    UnderWay,
}

impl Planned {
    /// Where a task planned over `days` stands against the work day: starting after it, finished before the next day, or under way.
    pub fn against(work_day: Date, days: Window) -> Self {
        let next = work_day.epoch_day() + 1;
        let (starts, ends) = (days.starts_on().epoch_day(), days.ends_on().epoch_day());
        if starts == next {
            Self::Tomorrow
        } else if starts > next {
            Self::In(starts - work_day.epoch_day())
        } else if ends < next {
            Self::Late(next - ends)
        } else {
            Self::UnderWay
        }
    }
}

impl fmt::Display for Planned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tomorrow => f.write_str("Tomorrow"),
            Self::In(days) => std::write!(f, "In {days} days"),
            Self::Late(1) => f.write_str("1 day late"),
            Self::Late(days) => std::write!(f, "{days} days late"),
            Self::UnderWay => f.write_str("Under way"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Date, Planned, Window};

    fn planned(work_day: &str, starts: &str, ends: &str) -> String {
        let day = |text: &str| Date::parse(text).unwrap_or(Date::EPOCH);
        Window::new(day(starts), day(ends))
            .map_or_else(String::new, |days| Planned::against(day(work_day), days).to_string())
    }

    #[test]
    fn a_task_is_planned_against_the_work_day_across_months_and_years() {
        assert_eq!(planned("2026-12-01", "2026-12-02", "2026-12-03"), "Tomorrow");
        assert_eq!(planned("2026-12-01", "2026-12-07", "2026-12-08"), "In 6 days");
        assert_eq!(planned("2026-12-01", "2026-11-29", "2026-11-30"), "2 days late");
        assert_eq!(planned("2026-12-01", "2026-11-25", "2026-12-01"), "1 day late");
        assert_eq!(planned("2026-12-01", "2026-11-30", "2026-12-04"), "Under way");
        assert_eq!(planned("2026-12-31", "2027-01-01", "2027-01-01"), "Tomorrow");
        assert_eq!(planned("2028-02-28", "2028-03-01", "2028-03-01"), "In 2 days");
    }
}
