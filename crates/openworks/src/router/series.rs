use std::fmt;

use openworks_core::{Call, Date, Fail, Tx, Value};
use openworks_db::orgs::UTC_OFFSET;
use openworks_db::series::NEXT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UtcOffset {
    minutes: i64,
}

impl UtcOffset {
    pub(crate) fn parse(text: &str) -> Result<Self, Fail> {
        let invalid = || Fail::Invalid(format!("a time zone is an offset from -12:00 to +14:00, not {text}"));
        let (sign, clock) = match text.split_at_checked(1) {
            Some(("+", clock)) => (1, clock),
            Some(("-", clock)) => (-1, clock),
            _ => return Err(invalid()),
        };
        let (hours, minutes) = clock.split_once(':').ok_or_else(invalid)?;
        if hours.len() != 2 || minutes.len() != 2 {
            return Err(invalid());
        }
        let hours: i64 = hours.parse().map_err(|_| invalid())?;
        let minutes: i64 = minutes.parse().map_err(|_| invalid())?;
        let offset = sign * (hours * 60 + minutes);
        if minutes >= 60 || !(-12 * 60..=14 * 60).contains(&offset) {
            return Err(invalid());
        }
        Ok(Self { minutes: offset })
    }

    pub(crate) const fn minutes(self) -> i64 {
        self.minutes
    }

    pub(crate) fn of_org(call: &Call, tx: &mut dyn Tx) -> Result<Self, Fail> {
        let rows = tx.run(UTC_OFFSET, &[Value::Text(call.who.org.0.clone())])?;
        match rows.first().and_then(|row| row.first()) {
            None => Ok(Self { minutes: 0 }),
            Some(Value::Int(minutes)) => Ok(Self { minutes: *minutes }),
            Some(_) => Err(Fail::Store(
                "an org's offset from UTC is a whole number of minutes".to_owned(),
            )),
        }
    }
}

impl fmt::Display for UtcOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.minutes < 0 { '-' } else { '+' };
        let minutes = self.minutes.abs();
        write!(f, "{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

/// When a series starts again at one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Never,
    Year,
    Month,
}

/// A number series: a counter row per org and period, its numbers written by a pattern with `{period}` and `{n}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Series {
    pub key: &'static str,
    pub pattern: &'static str,
    pub period: Period,
}

impl Series {
    /// Takes the next number in the write's transaction, its period read in the org's time zone: a rolled-back write burns none, a committed one is never reused.
    pub fn next(&self, call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
        let offset = UtcOffset::of_org(call, tx)?;
        let day = Date::on(call.at, offset.minutes)
            .ok_or_else(|| Fail::Invalid("the time is past the year 9999".to_owned()))?
            .to_string();
        let period = self.label(&day);
        let rows = tx.run(
            NEXT,
            &[
                Value::Text(call.who.org.0.clone()),
                Value::Text(self.key.to_owned()),
                Value::Text(period.clone()),
            ],
        )?;
        let Some(Value::Int(n)) = rows.first().and_then(|row| row.first()) else {
            return Err(Fail::Store(format!("series {} gave no number", self.key)));
        };
        Ok(self.pattern.replace("{period}", &period).replace("{n}", &n.to_string()))
    }

    fn label(&self, day: &str) -> String {
        match self.period {
            Period::Never => String::new(),
            Period::Year => day.get(..4).unwrap_or_default().to_owned(),
            Period::Month => day.get(..7).unwrap_or_default().to_owned(),
        }
    }
}
