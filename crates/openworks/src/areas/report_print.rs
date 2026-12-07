use openworks_core::{Call, Declaration, Fail, Mount, Reach, Row, Tx, Value, Word};
use openworks_db::reports::{
    GET, ISSUES as ISSUES_SQL, PHOTOS as PHOTOS_SQL, PLAN, PRINTED_HOURS, PRINTED_PROGRESS, WEATHER as WEATHER_SQL,
};
use openworks_db::{jobs, tasks};

use crate::clients::org;
use crate::jobs::job;
use crate::projects::{plain, text};
use crate::reports::report;

/// Prints the report with the body's id as plain text from its template: its day, status, hours, progress, weather, issues, photos and its plan for the next days.
pub const PRINT: Declaration = openworks_core::read!(
    "print",
    needs: Read,
    queries: [GET, jobs::GET, PRINTED_HOURS, PRINTED_PROGRESS, WEATHER_SQL, ISSUES_SQL, PHOTOS_SQL, tasks::LIST, PLAN],
    print,
);

const TEMPLATE: &str = include_str!("../../templates/daily_report.txt");

const JOB: usize = 1;
const DAY: usize = 2;
const NUMBER: usize = 3;
const STATUS: usize = 4;
const VERSION: usize = 5;
const VOID_REASON: usize = 6;
const JOB_NUMBER: usize = 2;

fn print(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let row = report(who, tx, id, Word::Read)?;
    let job = job(who, tx, &plain(row.get(JOB)), Word::Read)?;
    let params = [org(who), text(id)];
    let mut summed = 0;
    let hours = tx.run(PRINTED_HOURS, &params)?;
    let hours = items(&hours, |row| {
        let hundredths = int(row.get(3));
        summed += hundredths;
        vec![
            ("worker", shown(row.first())),
            ("task", shown(row.get(1))),
            ("kind", shown(row.get(2))),
            ("hours", hundredths_shown(hundredths)),
        ]
    });
    let progress = items(&tx.run(PRINTED_PROGRESS, &params)?, |row| {
        vec![("task", shown(row.first())), ("percent", shown(row.get(1)))]
    });
    let weather = items(&tx.run(WEATHER_SQL, &params)?, |row| {
        vec![
            ("starts", shown(row.first())),
            ("ends", shown(row.get(1))),
            ("condition", shown(row.get(2))),
        ]
    });
    let issues = items(&tx.run(ISSUES_SQL, &params)?, |row| {
        vec![("line", shown(row.first())), ("body", shown(row.get(1)))]
    });
    let photos = items(&tx.run(PHOTOS_SQL, &params)?, |row| {
        vec![("name", shown(row.get(2))), ("size", shown(row.get(3)))]
    });
    let voided: Vec<Fields> = match row.get(VOID_REASON) {
        Some(Value::Text(reason)) => vec![vec![("reason", Field::Text(reason.clone()))]],
        _ => Vec::new(),
    };
    let fields = vec![
        ("number", Field::Text(shown(row.get(NUMBER)))),
        ("job", Field::Text(shown(job.get(JOB_NUMBER)))),
        ("day", Field::Text(shown(row.get(DAY)))),
        ("status", Field::Text(shown(row.get(STATUS)))),
        ("version", Field::Text(shown(row.get(VERSION)))),
        ("voided", Field::List(voided)),
        ("hours", Field::List(hours)),
        ("summed", Field::Text(hundredths_shown(summed))),
        ("progress", Field::List(progress)),
        ("weather", Field::List(weather)),
        ("issues", Field::List(issues)),
        ("photos", Field::List(photos)),
        (
            "tomorrow",
            Field::List(crate::report_plan::printed(who, tx, &row, &job)?),
        ),
    ];
    render(TEMPLATE, &fields)
}

pub(crate) enum Field {
    Text(String),
    List(Vec<Fields>),
}

pub(crate) type Fields = Vec<(&'static str, Field)>;

fn items(rows: &[Row], mut item: impl FnMut(&Row) -> Vec<(&'static str, String)>) -> Vec<Fields> {
    rows.iter()
        .map(|row| {
            item(row)
                .into_iter()
                .map(|(name, value)| (name, Field::Text(value)))
                .collect()
        })
        .collect()
}

pub(crate) fn render(template: &str, fields: &Fields) -> Result<String, Fail> {
    let broken = |tag: &str| Fail::Store(format!("the print template has no field {tag}"));
    let mut printed = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("{{") {
        printed.push_str(before);
        let (tag, after) = after.split_once("}}").ok_or_else(|| broken(after))?;
        let name = tag.strip_prefix('#').unwrap_or(tag);
        let field = fields.iter().find(|(key, _)| *key == name).map(|(_, field)| field);
        rest = match field {
            Some(Field::Text(value)) if name == tag => {
                printed.push_str(value);
                after
            }
            Some(Field::List(items)) if name != tag => {
                let (inner, after) = after
                    .split_once(&format!("{{{{/{name}}}}}"))
                    .ok_or_else(|| broken(tag))?;
                for item in items {
                    printed.push_str(&render(inner, item)?);
                }
                after
            }
            _ => return Err(broken(tag)),
        };
    }
    printed.push_str(rest);
    Ok(printed)
}

pub(crate) fn shown(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(text)) => text.clone(),
        Some(Value::Int(int)) => int.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn int(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Int(int)) => *int,
        _ => 0,
    }
}

fn hundredths_shown(hundredths: i64) -> String {
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/daily-reports", "daily_reports").operation(&PRINT, Reach::Org)
}
