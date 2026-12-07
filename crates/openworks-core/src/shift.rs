use std::fmt;

use crate::Fail;

/// A worker's time on a report's day in minutes from its midnight; an end before its start is past midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    starts: i64,
    ends: i64,
}

impl Shift {
    /// The shift between two `HH:MM` clock times.
    pub fn new(starts: &str, ends: &str) -> Result<Self, Fail> {
        let minutes =
            |time: &str| clock_minutes(time).ok_or_else(|| Fail::Invalid(format!("not an HH:MM time: {time}")));
        let (starts, ends) = (minutes(starts)?, minutes(ends)?);
        Ok(Self {
            starts,
            ends: starts + (ends - starts).rem_euclid(DAY),
        })
    }

    /// The hundredths of an hour it holds less a break, refused when none are left or typed hours disagree.
    pub fn worked(self, break_minutes: i64, typed: Option<i64>) -> Result<i64, Fail> {
        let minutes = self.ends - self.starts - break_minutes;
        let less = format!("{self} less a {break_minutes} minute break");
        let hours = (minutes * 100 + 30) / 60;
        match typed {
            _ if minutes <= 0 => Err(Fail::Invalid(format!("{less} is no hours"))),
            Some(typed) if typed != hours => Err(Fail::Invalid(format!(
                "typed hours {} disagree with {less}, {}",
                shown(typed),
                shown(hours)
            ))),
            _ => Ok(hours),
        }
    }

    /// Whether it shares a minute with another shift on the same day.
    pub const fn overlaps(self, other: Self) -> bool {
        self.starts < other.ends && other.starts < self.ends
    }
}

impl fmt::Display for Shift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let clock = |minutes: i64| format!("{:02}:{:02}", minutes % DAY / 60, minutes % 60);
        write!(f, "{} to {}", clock(self.starts), clock(self.ends))
    }
}

const DAY: i64 = 24 * 60;

fn shown(hundredths: i64) -> String {
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// The minutes from midnight of an `HH:MM` clock time, or `None` if it is not one.
pub fn clock_minutes(time: &str) -> Option<i64> {
    let (h, m) = time.split_once(':')?;
    let two_digits = |part: &str| {
        (part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<i64>().ok())
            .flatten()
    };
    let (h, m) = (two_digits(h)?, two_digits(m)?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
