use openworks_core::{Call, Declaration, Fail, Mount, Reach, Tx, Value, Word};
use openworks_db::reports::{
    GET, ISSUES as ISSUES_SQL, PHOTOS as PHOTOS_SQL, PLAN, PRINTED_HOURS, PRINTED_PROGRESS, WEATHER as WEATHER_SQL,
};
use openworks_db::{jobs, photos, tasks};

use crate::clients::org;
use crate::jobs::job;
use crate::projects::{plain, text};
use crate::reports::report;
use crate::router::print::{Field, items, render, shown};

/// Prints the report with the body's id as plain text from its template: its day, version, hours, progress, weather, issues, photos with their marks and its plan for the next days.
pub const PRINT: Declaration = openworks_core::read!(
    "print",
    needs: Read,
    queries: [GET, jobs::GET, PRINTED_HOURS, PRINTED_PROGRESS, WEATHER_SQL, ISSUES_SQL, PHOTOS_SQL, photos::MARKS, tasks::LIST, PLAN],
    print,
);

const TEMPLATE: &str = include_str!("../../templates/daily_report.txt");

const JOB: usize = 1;
const DAY: usize = 2;
const NUMBER: usize = 3;
const VERSION: usize = 4;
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
    let mut photos = Vec::new();
    for row in tx.run(PHOTOS_SQL, &params)? {
        let mut photo = vec![
            ("name", Field::Text(shown(row.get(2)))),
            ("size", Field::Text(shown(row.get(3)))),
        ];
        photo.extend(crate::photos::printed(who, tx, row.first())?);
        photos.push(photo);
    }
    let fields = vec![
        ("number", Field::Text(shown(row.get(NUMBER)))),
        ("job", Field::Text(shown(job.get(JOB_NUMBER)))),
        ("day", Field::Text(shown(row.get(DAY)))),
        ("version", Field::Text(shown(row.get(VERSION)))),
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
