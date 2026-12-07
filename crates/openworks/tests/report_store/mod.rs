use std::collections::BTreeMap;

use openworks_core::{Fail, Row, Tx, Value};
use openworks_db::{attachments, jobs, photos, reports, series, tasks, workers};

use crate::kept::Versions;
use crate::table::{Trail, change, select, text};

/// The rows of reports and their details, with the jobs, tasks and workers they name.
#[derive(Clone, Default)]
pub struct Store {
    pub kinds: Vec<Row>,
    pub reports: Vec<Row>,
    pub hours: Vec<Row>,
    pub progress: Vec<Row>,
    pub weather: Vec<Row>,
    pub issues: Vec<Row>,
    pub photos: Vec<Row>,
    pub marks: Vec<Row>,
    pub plan: Vec<Row>,
    pub files: Vec<Row>,
    pub archived: Vec<Value>,
    pub last: i64,
    pub trail: Trail,
    pub versions: Versions,
}

fn int(value: &Value) -> i64 {
    match value {
        Value::Int(int) => *int,
        _ => 0,
    }
}

pub fn plain(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        _ => String::new(),
    }
}

fn of(table: &[Row], p: &[Value]) -> Vec<Row> {
    select(table, |row| row[..2] == p[..2])
        .into_iter()
        .map(|row| row[1..].to_vec())
        .collect()
}

fn name_of(id: &Value) -> String {
    let id = plain(id);
    id[..1].to_uppercase() + &id[1..]
}

fn task_named(id: &Value) -> (&'static str, i64) {
    if *id == text("t1") { ("Dig", 1) } else { ("Pour", 2) }
}

impl Store {
    fn by_day(&self, p: &[Value]) -> Vec<Row> {
        let mut sums: BTreeMap<(String, String), Row> = BTreeMap::new();
        let counted = self
            .reports
            .iter()
            .filter(|r| r[0] == p[0] && r[2] == p[1] && r[7] == Value::Null);
        for report in counted {
            for hour in self.hours.iter().filter(|h| h[..2] == report[..2]) {
                let key = (plain(&report[3]), plain(&hour[4]));
                let sum = sums
                    .entry(key)
                    .or_insert_with(|| vec![report[1].clone(), report[3].clone(), hour[4].clone(), Value::Int(0)]);
                sum[3] = Value::Int(int(&sum[3]) + int(&hour[5]));
            }
        }
        sums.into_values().collect()
    }

    fn report_rows(&mut self, sql: &'static str, p: &[Value]) -> Vec<Row> {
        match sql {
            reports::LIST => {
                let mut rows = select(&self.reports, |r| r[0] == p[0] && r[2] == p[1] && r[7] == Value::Null);
                rows.sort_by_key(|r| plain(&r[2]));
                rows.into_iter().map(|r| r[..6].to_vec()).collect()
            }
            reports::GET => select(&self.reports, |r| r[..2] == p[..2]),
            reports::FIND => select(&self.reports, |r| r[0] == p[0] && r[2] == p[1] && r[3] == p[2])
                .into_iter()
                .map(|r| vec![r[0].clone(), r[6].clone()])
                .collect(),
            reports::ADD => {
                self.reports.push([p, &[Value::Int(1), text(""), Value::Null]].concat());
                Vec::new()
            }
            reports::BUMP => self
                .reports
                .iter_mut()
                .find(|r| r[..2] == p[..2])
                .map(|r| {
                    r[5] = Value::Int(int(&r[5]) + 1);
                    vec![r[5].clone()]
                })
                .into_iter()
                .collect(),
            reports::SNAPSHOT => self.snapshot(p),
            reports::PLAN | reports::CLEAR_PLAN | reports::ADD_PLAN | reports::PLAN_NOTE => self.plan_rows(sql, p),
            reports::DELETE => change(
                &mut self.reports,
                |r| r[..2] == p[..2] && r[7] == Value::Null,
                |r| r[7] = p[2].clone(),
            ),
            reports::RESTORE => change(
                &mut self.reports,
                |r| r[..2] == p[..2] && r[7] != Value::Null,
                |r| r[7] = Value::Null,
            ),
            reports::PRINTED_HOURS => self.printed_hours(p),
            reports::PRINTED_PROGRESS => self.printed_progress(p),
            reports::HOURS => {
                let mut rows = of(&self.hours, p);
                rows.sort_by_key(|h| (plain(&h[0]), plain(&h[1]), plain(&h[2])));
                rows
            }
            reports::CLEAR_HOURS => {
                self.hours.retain(|h| h[..2] != p[..2]);
                Vec::new()
            }
            reports::ADD_HOURS => {
                self.hours.push(p.to_vec());
                Vec::new()
            }
            reports::BY_DAY => self.by_day(p),
            reports::REPORTED => {
                let on_task = self.hours.iter().filter(|h| h[0] == p[0] && h[3] == p[1]);
                vec![vec![Value::Int(on_task.map(|h| int(&h[5])).sum())]]
            }
            _ => self.detail_rows(sql, p),
        }
    }

    fn snapshot(&self, p: &[Value]) -> Vec<Row> {
        let field = |parts: &[Value], value: &Value| {
            let mut row = parts.to_vec();
            row.resize(4, Value::Null);
            row.push(value.clone());
            row
        };
        let number = |value: &Value| text(&int(value).to_string());
        let mut rows = Vec::new();
        for r in self.reports.iter().filter(|r| r[..2] == p[..2]) {
            if r[7] != Value::Null {
                rows.push(field(&[text("deleted")], &number(&r[7])));
            }
        }
        for h in self.hours.iter().filter(|h| h[..2] == p[..2]) {
            rows.push(field(
                &[text("hours"), h[2].clone(), h[3].clone(), h[4].clone()],
                &number(&h[5]),
            ));
            let keys = [h[2].clone(), h[3].clone(), h[4].clone()];
            for (what, value) in [("starts", &h[6]), ("ends", &h[7])] {
                if *value != Value::Null {
                    rows.push(field(&[[text(what)].as_slice(), &keys].concat(), value));
                }
            }
            if h[8] != Value::Int(0) {
                rows.push(field(&[[text("break")].as_slice(), &keys].concat(), &number(&h[8])));
            }
        }
        for g in self.progress.iter().filter(|g| g[..2] == p[..2]) {
            rows.push(field(&[text("progress"), g[2].clone()], &number(&g[3])));
        }
        for w in self.weather.iter().filter(|w| w[..2] == p[..2]) {
            rows.push(field(&[text("weather"), w[2].clone(), text("ends")], &w[3]));
            rows.push(field(&[text("weather"), w[2].clone(), text("condition")], &w[4]));
        }
        for i in self.issues.iter().filter(|i| i[..2] == p[..2]) {
            rows.push(field(&[text("issues"), number(&i[2])], &i[3]));
        }
        for f in self.photos.iter().filter(|f| f[0] == p[0] && f[2] == p[1]) {
            rows.push(field(&[text("photos"), f[1].clone()], &f[3]));
        }
        for t in self.plan.iter().filter(|t| t[..2] == p[..2]) {
            rows.push(field(&[text("plan"), t[2].clone()], &t[3]));
        }
        for r in self.reports.iter().filter(|r| r[..2] == p[..2] && r[6] != text("")) {
            rows.push(field(&[text("plan_note")], &r[6]));
        }
        rows
    }

    fn plan_rows(&mut self, sql: &'static str, p: &[Value]) -> Vec<Row> {
        match sql {
            reports::PLAN => of(&self.plan, p),
            reports::CLEAR_PLAN => {
                self.plan.retain(|t| t[..2] != p[..2]);
                Vec::new()
            }
            reports::ADD_PLAN => {
                self.plan.push(p.to_vec());
                Vec::new()
            }
            _ => change(&mut self.reports, |r| r[..2] == p[..2], |r| r[6] = p[2].clone()),
        }
    }

    fn printed_hours(&self, p: &[Value]) -> Vec<Row> {
        let mut rows: Vec<(String, i64, i64, Row)> = of(&self.hours, p)
            .into_iter()
            .map(|h| {
                let (task, sort) = task_named(&h[1]);
                let kind = self.kinds.iter().find(|k| k[0] == p[0] && k[1] == h[2]).unwrap();
                let worker = name_of(&h[0]);
                let row = vec![text(&worker), text(task), kind[2].clone(), h[3].clone()];
                (worker, sort, int(&kind[3]), row)
            })
            .collect();
        rows.sort_by_key(|(worker, task, kind, _)| (worker.clone(), *task, *kind));
        rows.into_iter().map(|(.., row)| row).collect()
    }

    fn printed_progress(&self, p: &[Value]) -> Vec<Row> {
        let mut rows = of(&self.progress, p);
        rows.sort_by_key(|g| task_named(&g[0]).1);
        rows.into_iter()
            .map(|g| vec![text(task_named(&g[0]).0), g[1].clone()])
            .collect()
    }

    fn detail_rows(&mut self, sql: &'static str, p: &[Value]) -> Vec<Row> {
        match sql {
            reports::PROGRESS => of(&self.progress, p),
            reports::CLEAR_PROGRESS => {
                self.progress.retain(|g| g[..2] != p[..2]);
                Vec::new()
            }
            reports::ADD_PROGRESS => {
                self.progress.push(p.to_vec());
                Vec::new()
            }
            reports::WEATHER => of(&self.weather, p),
            reports::CLEAR_WEATHER => {
                self.weather.retain(|w| w[..2] != p[..2]);
                Vec::new()
            }
            reports::ADD_WEATHER => {
                self.weather.push(p.to_vec());
                Vec::new()
            }
            reports::ISSUES => of(&self.issues, p)
                .into_iter()
                .map(|i| vec![text(&int(&i[0]).to_string()), i[1].clone()])
                .collect(),
            reports::CLEAR_ISSUES => {
                self.issues.retain(|i| i[..2] != p[..2]);
                Vec::new()
            }
            reports::ADD_ISSUE => {
                self.issues.push(p.to_vec());
                Vec::new()
            }
            reports::CLEAR_PHOTOS => {
                self.photos.retain(|f| f[0] != p[0] || f[2] != p[1]);
                Vec::new()
            }
            reports::ADD_PHOTO => {
                self.photos.push(p.to_vec());
                Vec::new()
            }
            reports::PHOTOS => select(&self.photos, |f| f[0] == p[0] && f[2] == p[1])
                .into_iter()
                .filter_map(|f| {
                    let file = self.files.iter().find(|a| a[1] == f[0])?;
                    Some(vec![f[0].clone(), f[2].clone(), file[3].clone(), file[4].clone()])
                })
                .collect(),
            attachments::ADD => {
                self.files.push(p.to_vec());
                Vec::new()
            }
            photos::MARKS => select(&self.marks, |m| m[..2] == p[..2])
                .into_iter()
                .map(|m| m[1..].to_vec())
                .collect(),
            _ => Vec::new(),
        }
    }
}

fn job_row(id: &Value, status: &str) -> Row {
    let unset = Value::Null;
    vec![
        id.clone(),
        text("p1"),
        text("J-1"),
        text(status),
        unset.clone(),
        unset.clone(),
        unset,
        text("2026-01-01"),
    ]
}

fn task_row(id: &str, name: &str, offset: i64, days: i64, sort: i64) -> Row {
    let unset = Value::Null;
    vec![
        text(id),
        text("j1"),
        text(""),
        text(name),
        unset.clone(),
        Value::Int(offset),
        Value::Int(days),
        unset.clone(),
        unset.clone(),
        Value::Int(sort),
        text(""),
        unset,
    ]
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self.trail.run(sql, p).or_else(|| self.versions.run(sql, p)) {
            return Ok(rows);
        }
        let known = |ids: &[&str]| p[0] == text("o1") && ids.iter().any(|id| p[1] == text(id));
        let job = |status: &str| vec![job_row(&p[1], status)];
        let task = |job: &str| vec![vec![p[1].clone(), text(job)]];
        Ok(match sql {
            jobs::GET if known(&["j1", "j2"]) => job("open"),
            jobs::GET if known(&["jp"]) => job("proposed"),
            workers::GET if known(&["ada", "bo"]) => vec![vec![p[1].clone()]],
            tasks::GET if known(&["t1", "t2"]) => task("j1"),
            tasks::GET if known(&["t9"]) => task("j2"),
            tasks::LIST if known(&["j1"]) => vec![task_row("t1", "Dig", 0, 3, 1), task_row("t2", "Pour", 5, 2, 2)],
            tasks::ARCHIVE => {
                self.archived.push(p[1].clone());
                vec![vec![p[1].clone()]]
            }
            series::NEXT => {
                self.last += 1;
                vec![vec![Value::Int(self.last)]]
            }
            reports::KINDS => {
                let mut rows = select(&self.kinds, |kind| kind[0] == p[0]);
                rows.sort_by_key(|kind| (int(&kind[2]), plain(&kind[0])));
                rows
            }
            reports::KIND => of(&self.kinds, p).into_iter().map(|_| vec![p[1].clone()]).collect(),
            reports::KIND_SAVE => {
                self.kinds.retain(|kind| kind[..2] != p[..2]);
                self.kinds.push(p.to_vec());
                Vec::new()
            }
            _ => self.report_rows(sql, p),
        })
    }
}
