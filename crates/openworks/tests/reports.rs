#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod memory;
mod table;

use std::collections::BTreeMap;

use memory::{ok, send};
use openworks::{Openworks, Response};
use openworks_core::{Fail, Row, Tx, Value};
use openworks_db::{attachments, jobs, reports, series, tasks, workers};
use table::{Trail, change, select, text};

#[derive(Clone, Default)]
struct Store {
    kinds: Vec<Row>,
    reports: Vec<Row>,
    hours: Vec<Row>,
    progress: Vec<Row>,
    weather: Vec<Row>,
    issues: Vec<Row>,
    photos: Vec<Row>,
    files: Vec<Row>,
    archived: Vec<Value>,
    last: i64,
    trail: Trail,
}

fn int(value: &Value) -> i64 {
    match value {
        Value::Int(int) => *int,
        _ => 0,
    }
}

fn plain(value: &Value) -> String {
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
            .filter(|r| r[0] == p[0] && r[2] == p[1] && r[5] != text("voided"));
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
                let mut rows = select(&self.reports, |r| r[0] == p[0] && r[2] == p[1]);
                rows.sort_by_key(|r| plain(&r[2]));
                rows
            }
            reports::GET => select(&self.reports, |r| r[..2] == p[..2]),
            reports::FIND => select(&self.reports, |r| r[0] == p[0] && r[2] == p[1] && r[3] == p[2]),
            reports::ADD => {
                self.reports
                    .push([p, &[text("draft"), Value::Int(1), Value::Null]].concat());
                Vec::new()
            }
            reports::EDIT => change(
                &mut self.reports,
                |r| r[..2] == p[..2] && (r[5] == text("draft") || r[5] == text("submitted")),
                |r| r[6] = Value::Int(int(&r[6]) + 1),
            ),
            reports::MOVE => change(
                &mut self.reports,
                |r| r[..2] == p[..2] && r[5] == p[3],
                |r| {
                    r[5] = p[2].clone();
                    r[6] = Value::Int(int(&r[6]) + 1);
                    r[7] = p[4].clone();
                },
            ),
            reports::DISCARD => {
                let found = select(&self.reports, |r| r[..2] == p[..2] && r[5] == text("draft"));
                self.reports.retain(|r| r[..2] != p[..2] || r[5] != text("draft"));
                found.into_iter().map(|r| vec![r[0].clone()]).collect()
            }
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
            _ => Vec::new(),
        }
    }
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self.trail.run(sql, p) {
            return Ok(rows);
        }
        let known = |ids: &[&str]| p[0] == text("o1") && ids.iter().any(|id| p[1] == text(id));
        let job = |status: &str| vec![vec![p[1].clone(), text("p1"), text("J-1"), text(status)]];
        let task = |job: &str| vec![vec![p[1].clone(), text(job)]];
        Ok(match sql {
            jobs::GET if known(&["j1", "j2"]) => job("open"),
            jobs::GET if known(&["jp"]) => job("proposed"),
            workers::GET if known(&["ada", "bo"]) => vec![vec![p[1].clone()]],
            tasks::GET if known(&["t1", "t2"]) => task("j1"),
            tasks::GET if known(&["t9"]) => task("j2"),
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

type TestHost = memory::TestHost<Store>;

fn report(id: &str, day: &str, number: u8, version: u8) -> String {
    listed(id, day, number, "draft", version)
}

fn listed(id: &str, day: &str, number: u8, status: &str, version: u8) -> String {
    format!(
        r#"{{"id":"{id}","job_id":"j1","day":"{day}","number":"R-2023-{number}","status":"{status}","version":{version},"void_reason":null,"ext":{{}}}}"#
    )
}

fn refused(post: impl Fn(&str, &str, &str) -> Response, cases: &[(&str, &str, &str, u16)]) {
    for (path, who, body, status) in cases {
        assert_eq!(post(path, who, body).status, *status, "{path} as {who}: {body}");
    }
}

fn kinds(post: impl Fn(&str, &str, &str) -> Response) {
    ok(post("/projects/hour-kind-save", "owner", "regular\nRegular\n1"));
    ok(post("/projects/hour-kind-save", "owner", "overtime\nOvertime\n2"));
}

fn reported(post: impl Fn(&str, &str, &str) -> Response) -> String {
    kinds(&post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let hours = format!("{id}\nada\tt1\tregular\t800");
    ok(post("/daily-reports/set-hours", "owner", &hours));
    id
}

#[test]
fn the_company_keeps_its_own_kinds_of_hour() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);

    kinds(post);
    assert_eq!(
        ok(post("/projects/hour-kind-save", "owner", "regular\nNormal\n3")),
        "regular"
    );
    assert_eq!(
        ok(post("/projects/hour-kinds", "viewer", "")),
        concat!(
            r#"[{"id":"overtime","name":"Overtime","sort":2,"ext":{}},"#,
            r#"{"id":"regular","name":"Normal","sort":3,"ext":{}}]"#
        )
    );
    refused(
        post,
        &[
            ("/projects/hour-kind-save", "owner", "night shift\nNight\n", 400),
            ("/projects/hour-kind-save", "owner", "night\n\n", 400),
            ("/projects/hour-kind-save", "owner", "night\nNight\n-1", 400),
            ("/projects/hour-kind-save", "manager", "night\nNight\n", 403),
        ],
    );
    assert_eq!(host.store().kinds.len(), 2);
    assert_eq!(host.store().trail.events.len(), 3);
}

#[test]
fn a_job_has_one_numbered_report_a_day() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);

    let tuesday = ok(post("/daily-reports/save", "member", "j1\n2026-01-06"));
    let monday = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    assert_eq!(ok(post("/daily-reports/save", "owner", "j1\n2026-01-06")), tuesday);
    let listed = format!(
        "[{},{}]",
        report(&monday, "2026-01-05", 2, 1),
        report(&tuesday, "2026-01-06", 1, 1)
    );
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), listed);

    refused(
        post,
        &[
            ("/daily-reports/save", "owner", "jp\n2026-01-05", 400),
            ("/daily-reports/save", "owner", "j1\n5 Jan", 400),
            ("/daily-reports/save", "owner", "nojob\n2026-01-05", 404),
            ("/daily-reports/save", "other", "j1\n2026-01-05", 404),
            ("/daily-reports/save", "viewer", "j1\n2026-01-07", 403),
            ("/daily-reports/list", "other", "j1", 404),
        ],
    );
    assert_eq!(host.store().reports.len(), 2);
}

#[test]
fn a_report_holds_hours_per_worker_task_and_kind_and_each_edit_is_a_new_version() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    kinds(post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let hours = format!("{id}\nada\tt1\tregular\t800\nada\tt1\tovertime\t150\nbo\tt2\tregular\t400");
    assert_eq!(ok(post("/daily-reports/set-hours", "member", &hours)), id);
    assert_eq!(
        ok(post("/daily-reports/hours", "viewer", &id)),
        concat!(
            r#"[{"id":"ada","task_id":"t1","kind":"overtime","hours":150,"starts":null,"ends":null,"break_minutes":0,"ext":{}},"#,
            r#"{"id":"ada","task_id":"t1","kind":"regular","hours":800,"starts":null,"ends":null,"break_minutes":0,"ext":{}},"#,
            r#"{"id":"bo","task_id":"t2","kind":"regular","hours":400,"starts":null,"ends":null,"break_minutes":0,"ext":{}}]"#
        )
    );
    assert_eq!(ok(post("/daily-reports/set-hours", "owner", &hours)), id);
    assert_eq!(host.store().hours.len(), 3);
    let listed = ok(post("/daily-reports/list", "viewer", "j1"));
    assert_eq!(listed, format!("[{}]", report(&id, "2026-01-05", 1, 3)));

    assert_eq!(host.store().trail.events.len(), 5);
}

#[test]
fn hours_name_a_known_worker_a_task_of_the_job_a_kind_and_more_than_none() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = reported(post);

    for (who, lines, status) in [
        ("owner", "nobody\tt1\tregular\t800", 404),
        ("owner", "ada\tt9\tregular\t800", 400),
        ("owner", "ada\tt1\tnight\t800", 404),
        ("owner", "ada\tt1\tregular\t0", 400),
        ("owner", "ada\tt1\tregular\t7.5", 400),
        ("owner", "ada\tt1\tregular", 400),
        ("owner", "ada\tt1\tregular\t1\nada\tt1\tregular\t2", 400),
        ("viewer", "ada\tt1\tregular\t800", 403),
        ("other", "ada\tt1\tregular\t800", 404),
    ] {
        let answered = post("/daily-reports/set-hours", who, &format!("{id}\n{lines}"));
        assert_eq!(answered.status, status, "{who}: {lines}: {}", answered.body);
    }
    assert_eq!(
        post("/daily-reports/set-hours", "owner", "nothing\nada\tt1\tregular\t1").status,
        404
    );
    assert_eq!(post("/daily-reports/hours", "other", &id).status, 404);

    ok(post("/daily-reports/submit", "member", &id));
    ok(post("/daily-reports/approve", "manager", &id));
    let approved = post(
        "/daily-reports/set-hours",
        "owner",
        &format!("{id}\nada\tt1\tregular\t1"),
    );
    assert_eq!(
        approved.body,
        format!("invalid: report {id} is approved and cannot be changed")
    );
    assert_eq!(host.store().hours.len(), 1);
    assert_eq!(host.store().hours[0][5], Value::Int(800));
    assert_eq!(host.store().reports[0][6], Value::Int(4));
}

#[test]
fn hours_are_worked_out_from_a_start_an_end_and_a_break_past_midnight_too_or_typed() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    kinds(post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let set = |lines: &str| post("/daily-reports/set-hours", "member", &format!("{id}\n{lines}"));

    let lines = [
        "ada\tt1\tregular\t\t07:00\t15:00",
        "ada\tt2\tregular\t\t22:00\t06:30\t30",
        "bo\tt1\tregular\t750\t07:00\t15:00\t30",
        "bo\tt2\tovertime\t125",
    ];
    assert_eq!(ok(set(&lines.join("\n"))), id);
    assert_eq!(
        ok(post("/daily-reports/hours", "viewer", &id)),
        concat!(
            r#"[{"id":"ada","task_id":"t1","kind":"regular","hours":800,"starts":"07:00","ends":"15:00","break_minutes":0,"ext":{}},"#,
            r#"{"id":"ada","task_id":"t2","kind":"regular","hours":800,"starts":"22:00","ends":"06:30","break_minutes":30,"ext":{}},"#,
            r#"{"id":"bo","task_id":"t1","kind":"regular","hours":750,"starts":"07:00","ends":"15:00","break_minutes":30,"ext":{}},"#,
            r#"{"id":"bo","task_id":"t2","kind":"overtime","hours":125,"starts":null,"ends":null,"break_minutes":0,"ext":{}}]"#
        )
    );

    let disagree = set("ada\tt1\tregular\t800\t07:00\t15:00\t30");
    assert_eq!(
        disagree.body,
        "invalid: typed hours 8.00 disagree with 07:00 to 15:00 less a 30 minute break, 7.50"
    );
    for lines in [
        "ada\tt1\tregular\t\t07:00",
        "ada\tt1\tregular\t\t\t15:00",
        "ada\tt1\tregular\t\t\t\t30",
        "ada\tt1\tregular\t800\t\t\t30",
        "ada\tt1\tregular\t\t7:00\t15:00",
        "ada\tt1\tregular\t\t07:00\t24:00",
        "ada\tt1\tregular\t\t07:00\t07:00",
        "ada\tt1\tregular\t\t07:00\t08:00\t60",
        "ada\tt1\tregular\t\t07:00\t08:00\t-5",
        "ada\tt1\tregular\t\t07:00\t08:00\t0\textra",
        "ada\tt1\tregular\t",
    ] {
        let answered = set(lines);
        assert_eq!(answered.status, 400, "{lines}: {}", answered.body);
    }
    assert_eq!(host.store().hours.len(), 4);
}

#[test]
fn the_same_worker_on_overlapping_times_on_two_jobs_saves() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    kinds(post);
    let first = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let second = ok(post("/daily-reports/save", "owner", "j2\n2026-01-05"));

    let on_first = format!("{first}\nada\tt1\tregular\t\t07:00\t15:00");
    let on_second = format!("{second}\nada\tt9\tregular\t\t14:00\t18:00");
    assert_eq!(ok(post("/daily-reports/set-hours", "owner", &on_first)), first);
    assert_eq!(ok(post("/daily-reports/set-hours", "owner", &on_second)), second);
    assert_eq!(host.store().hours.len(), 2);
}

#[test]
fn a_report_declares_progress_per_task() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let set = |lines: &str| post("/daily-reports/set-progress", "member", &format!("{id}\n{lines}"));
    assert_eq!(ok(set("t1\t40\nt2\t100")), id);
    assert_eq!(ok(set("t1\t55")), id);
    assert_eq!(
        ok(post("/daily-reports/progress", "viewer", &id)),
        r#"[{"id":"t1","percent":55,"ext":{}}]"#
    );

    let line = |line: &str| format!("{id}\n{line}");
    refused(
        post,
        &[
            ("/daily-reports/set-progress", "owner", &line("t1\t101"), 400),
            ("/daily-reports/set-progress", "owner", &line("t1\t-5"), 400),
            ("/daily-reports/set-progress", "owner", &line("t9\t10"), 400),
            ("/daily-reports/set-progress", "owner", &line("t7\t10"), 404),
            ("/daily-reports/set-progress", "owner", &line("t1\t10\nt1\t20"), 400),
            ("/daily-reports/set-progress", "viewer", &line("t1\t10"), 403),
        ],
    );
    ok(post("/daily-reports/submit", "owner", &id));
    ok(post("/daily-reports/void", "owner", &format!("{id}\nRained off")));
    assert_eq!(
        post("/daily-reports/set-progress", "owner", &line("t1\t60")).status,
        400
    );
    assert_eq!(host.store().progress.len(), 1);
    assert_eq!(host.store().reports[0][6], Value::Int(5));
}

#[test]
fn a_job_s_hours_add_up_by_day_and_kind_without_voided_reports() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    kinds(post);
    let mut ids = Vec::new();
    for (day, hours) in [
        (
            "2026-01-06",
            "ada\tt1\tregular\t800\nbo\tt2\tregular\t400\nbo\tt2\tovertime\t200",
        ),
        ("2026-01-05", "ada\tt1\tregular\t700"),
        ("2026-01-07", "ada\tt1\tregular\t500"),
    ] {
        let id = ok(post("/daily-reports/save", "owner", &format!("j1\n{day}")));
        ok(post("/daily-reports/set-hours", "owner", &format!("{id}\n{hours}")));
        ids.push(id);
    }
    ok(post("/daily-reports/submit", "owner", &ids[2]));
    ok(post(
        "/daily-reports/void",
        "manager",
        &format!("{}\nWrong job", ids[2]),
    ));

    let row = |id: &str, day: &str, kind: &str, hours: u16| {
        format!(r#"{{"id":"{id}","day":"{day}","kind":"{kind}","hours":{hours},"ext":{{}}}}"#)
    };
    let expected = [
        row(&ids[1], "2026-01-05", "regular", 700),
        row(&ids[0], "2026-01-06", "overtime", 200),
        row(&ids[0], "2026-01-06", "regular", 1200),
    ];
    let summed = ok(post("/daily-reports/hours-by-day", "viewer", "j1"));
    assert_eq!(summed, format!("[{}]", expected.join(",")));
    assert_eq!(post("/daily-reports/hours-by-day", "other", "j1").status, 404);
}

fn status_of(host: &TestHost, id: &str) -> Option<String> {
    let store = host.store();
    let row = store.reports.iter().find(|r| r[1] == text(id))?;
    Some(plain(&row[5]))
}

#[test]
fn a_report_takes_every_step_of_its_statechart_and_no_other() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    kinds(post);
    let reach: [(&str, &[&str]); 4] = [
        ("draft", &[]),
        ("submitted", &["submit"]),
        ("approved", &["submit", "approve"]),
        ("voided", &["submit", "void"]),
    ];
    let statechart = [
        ("draft", "set-hours", Some("draft")),
        ("draft", "submit", Some("submitted")),
        ("draft", "discard", None),
        ("submitted", "set-hours", Some("submitted")),
        ("submitted", "approve", Some("approved")),
        ("submitted", "void", Some("voided")),
        ("approved", "reopen", Some("submitted")),
        ("voided", "restore", Some("submitted")),
    ];
    let steps = ["set-hours", "submit", "approve", "reopen", "void", "restore", "discard"];
    let body = |step: &str, id: &str| match step {
        "set-hours" => format!("{id}\nada\tt1\tregular\t100"),
        "void" => format!("{id}\nRained off"),
        _ => id.to_owned(),
    };

    let mut day = 0;
    for (from, path) in reach {
        for step in steps {
            day += 1;
            let id = ok(post("/daily-reports/save", "owner", &format!("j1\n2026-01-{day:02}")));
            for earlier in path {
                ok(post(&format!("/daily-reports/{earlier}"), "owner", &body(earlier, &id)));
            }
            let answered = post(&format!("/daily-reports/{step}"), "owner", &body(step, &id));
            let to = statechart.iter().find(|(at, by, _)| *at == from && *by == step);
            if let Some((.., to)) = to {
                assert_eq!(answered.status, 200, "{step} from {from}: {}", answered.body);
                assert_eq!(status_of(&host, &id).as_deref(), *to, "{step} from {from}");
            } else {
                assert_eq!(answered.status, 400, "{step} from {from}: {}", answered.body);
                assert_eq!(status_of(&host, &id).as_deref(), Some(from), "{step} from {from}");
            }
        }
    }
}

#[test]
fn only_a_submitted_report_is_voided_and_an_approved_one_is_reopened_first() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = reported(post);
    let void = |id: &str| post("/daily-reports/void", "owner", &format!("{id}\nRained off"));

    let draft = void(&id);
    assert_eq!(
        (draft.status, draft.body.as_str()),
        (400, &*format!("invalid: report {id} is draft and cannot be voided"))
    );
    ok(post("/daily-reports/submit", "owner", &id));
    ok(post("/daily-reports/approve", "owner", &id));
    let approved = void(&id);
    assert_eq!(
        (approved.status, approved.body.as_str()),
        (400, &*format!("invalid: report {id} is approved and cannot be voided"))
    );
    assert_eq!(status_of(&host, &id).as_deref(), Some("approved"));

    ok(post("/daily-reports/reopen", "owner", &id));
    assert_eq!(ok(void(&id)), id);
    assert_eq!(status_of(&host, &id).as_deref(), Some("voided"));
}

#[test]
fn a_report_is_voided_with_a_reason_and_restored_by_someone_who_approves() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    ok(post("/daily-reports/submit", "member", &id));
    let reason = format!("{id}\nWrong day");

    refused(
        post,
        &[
            ("/daily-reports/void", "manager", &id, 400),
            ("/daily-reports/void", "manager", &format!("{id}\n  "), 400),
            ("/daily-reports/void", "member", &reason, 403),
            ("/daily-reports/void", "other", &reason, 404),
        ],
    );
    assert_eq!(ok(post("/daily-reports/void", "manager", &reason)), id);
    let voided = listed(&id, "2026-01-05", 1, "voided", 3).replace("null", r#""Wrong day""#);
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), format!("[{voided}]"));

    refused(post, &[("/daily-reports/restore", "member", &id, 403)]);
    assert_eq!(ok(post("/daily-reports/restore", "manager", &id)), id);
    let restored = listed(&id, "2026-01-05", 1, "submitted", 4);
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), format!("[{restored}]"));

    ok(post("/daily-reports/approve", "manager", &id));
    refused(post, &[("/daily-reports/reopen", "member", &id, 403)]);
    assert_eq!(ok(post("/daily-reports/reopen", "manager", &id)), id);
    assert_eq!(status_of(&host, &id).as_deref(), Some("submitted"));

    let trail = &host.store().trail;
    let operations: Vec<Value> = trail.events.iter().map(|(operation, _)| operation.clone()).collect();
    let expected =
        ["save", "submit", "void", "restore", "approve", "reopen"].map(|op| text(&format!("daily_reports.{op}")));
    assert_eq!(operations, expected);
    assert_eq!(trail.audits, 6);
}

#[test]
fn a_draft_is_discarded_with_its_details_and_nothing_else_is() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = reported(post);
    let kept = ok(post("/daily-reports/save", "owner", "j1\n2026-01-06"));
    ok(post(
        "/daily-reports/set-hours",
        "owner",
        &format!("{kept}\nbo\tt2\tregular\t400"),
    ));
    ok(post("/daily-reports/set-progress", "owner", &format!("{id}\nt1\t40")));
    ok(post(
        "/daily-reports/set-weather",
        "owner",
        &format!("{id}\n07:00\t12:00\tclear"),
    ));
    ok(post(
        "/daily-reports/set-issues",
        "owner",
        &format!("{id}\nGate locked"),
    ));
    ok(post(
        "/daily-reports/photo-add",
        "owner",
        &format!("{id}\nt1\nwall.jpg\nJPEG"),
    ));
    ok(post("/daily-reports/submit", "owner", &kept));

    refused(
        post,
        &[
            ("/daily-reports/discard", "viewer", &id, 403),
            ("/daily-reports/discard", "other", &id, 404),
            ("/daily-reports/discard", "owner", &kept, 400),
        ],
    );
    assert_eq!(ok(post("/daily-reports/discard", "member", &id)), id);

    let store = host.store();
    assert_eq!(store.reports.len(), 1);
    assert_eq!(store.reports[0][1], text(&kept));
    assert_eq!(store.hours.len(), 1);
    assert_eq!(store.hours[0][1], text(&kept));
    let none = Vec::<Row>::new();
    assert_eq!(
        [&store.progress, &store.weather, &store.issues, &store.photos],
        [&none; 4]
    );
    assert_eq!(store.files.len(), 1);
    assert_eq!(store.trail.events.last().unwrap().0, text("daily_reports.discard"));
}

fn sample(post: impl Fn(&str, &str, &str) -> Response) -> String {
    kinds(&post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let hours = "bo\tt2\tregular\t400\nada\tt1\tovertime\t150\nada\tt1\tregular\t800\nada\tt2\tregular\t25";
    ok(post("/daily-reports/set-hours", "owner", &format!("{id}\n{hours}")));
    ok(post(
        "/daily-reports/set-progress",
        "owner",
        &format!("{id}\nt2\t10\nt1\t55"),
    ));
    ok(post(
        "/daily-reports/set-weather",
        "owner",
        &format!("{id}\n12:00\t17:30\train\n07:00\t12:00\tclear"),
    ));
    ok(post(
        "/daily-reports/set-issues",
        "owner",
        &format!("{id}\nGate locked\nNo access to the roof"),
    ));
    ok(post(
        "/daily-reports/photo-add",
        "owner",
        &format!("{id}\nt1\nwall.jpg\nJPEG"),
    ));
    ok(post("/daily-reports/submit", "member", &id));
    id
}

#[test]
fn an_approved_report_prints_from_its_template_as_its_golden() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = sample(post);
    ok(post("/daily-reports/approve", "manager", &id));

    assert_eq!(
        ok(post("/daily-reports/print", "viewer", &id)),
        include_str!("goldens/daily_report_approved.txt")
    );
    assert_eq!(post("/daily-reports/print", "other", &id).status, 404);
}

#[test]
fn a_voided_report_prints_its_reason_as_its_golden() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = sample(post);
    ok(post("/daily-reports/set-hours", "owner", &id));
    ok(post("/daily-reports/set-progress", "owner", &id));
    ok(post("/daily-reports/set-weather", "owner", &id));
    ok(post("/daily-reports/set-issues", "owner", &id));
    ok(post(
        "/daily-reports/void",
        "owner",
        &format!("{id}\nRained off before the start"),
    ));

    assert_eq!(
        ok(post("/daily-reports/print", "viewer", &id)),
        include_str!("goldens/daily_report_voided.txt")
    );
}

#[test]
fn a_task_with_hours_reported_on_it_is_not_archived() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = reported(post);

    let kept = post("/tasks/archive", "owner", "t1");
    assert_eq!(kept.body, "invalid: task t1 has hours reported on it");
    assert_eq!(ok(post("/tasks/archive", "owner", "t2")), "t2");
    ok(post("/daily-reports/set-hours", "owner", &id));
    assert_eq!(ok(post("/tasks/archive", "owner", "t1")), "t1");
    assert_eq!(host.store().archived, [text("t2"), text("t1")]);
}

#[test]
fn a_report_holds_weather_intervals_that_do_not_overlap() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let set = |lines: &str| post("/daily-reports/set-weather", "member", &format!("{id}\n{lines}"));
    assert_eq!(ok(set("12:00\t17:30\train\n07:00\t12:00\tclear")), id);
    assert_eq!(
        ok(post("/daily-reports/weather", "viewer", &id)),
        concat!(
            r#"[{"id":"07:00","ends":"12:00","condition":"clear","ext":{}},"#,
            r#"{"id":"12:00","ends":"17:30","condition":"rain","ext":{}}]"#
        )
    );

    let line = |line: &str| format!("{id}\n{line}");
    refused(
        post,
        &[
            (
                "/daily-reports/set-weather",
                "owner",
                &line("07:00\t12:00\tclear\n11:00\t13:00\train"),
                400,
            ),
            ("/daily-reports/set-weather", "owner", &line("12:00\t07:00\tclear"), 400),
            ("/daily-reports/set-weather", "owner", &line("07:00\t07:00\tclear"), 400),
            ("/daily-reports/set-weather", "owner", &line("7:00\t12:00\tclear"), 400),
            ("/daily-reports/set-weather", "owner", &line("07:00\t24:00\tclear"), 400),
            ("/daily-reports/set-weather", "owner", &line("07:00\t12:00\t"), 400),
            (
                "/daily-reports/set-weather",
                "viewer",
                &line("07:00\t12:00\tclear"),
                403,
            ),
            ("/daily-reports/set-weather", "other", &line("07:00\t12:00\tclear"), 404),
            ("/daily-reports/weather", "other", &id, 404),
        ],
    );
    ok(post("/daily-reports/submit", "owner", &id));
    ok(post("/daily-reports/approve", "owner", &id));
    assert_eq!(host.store().reports[0][6], Value::Int(4));
    assert_eq!(post("/daily-reports/set-weather", "owner", &line("")).status, 400);
    assert_eq!(host.store().weather.len(), 2);
    assert_eq!(host.store().reports[0][6], Value::Int(4));
    assert_eq!(host.store().trail.audits, 4);
    assert_eq!(host.store().trail.events.len(), 4);
}

#[test]
fn a_report_raises_issues_in_order_and_replaces_them_on_each_save() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let set = |lines: &str| post("/daily-reports/set-issues", "member", &format!("{id}\n{lines}"));
    assert_eq!(ok(set("Gate locked\nNo access to the roof")), id);
    assert_eq!(ok(set("No access to the roof\n\nScaffold missing")), id);
    assert_eq!(
        ok(post("/daily-reports/issues", "viewer", &id)),
        concat!(
            r#"[{"id":"1","body":"No access to the roof","ext":{}},"#,
            r#"{"id":"2","body":"Scaffold missing","ext":{}}]"#
        )
    );
    refused(
        post,
        &[
            ("/daily-reports/set-issues", "viewer", &format!("{id}\nLate"), 403),
            ("/daily-reports/set-issues", "other", &format!("{id}\nLate"), 404),
            ("/daily-reports/issues", "other", &id, 404),
        ],
    );
    ok(post("/daily-reports/submit", "owner", &id));
    ok(post("/daily-reports/void", "owner", &format!("{id}\nRained off")));
    assert_eq!(set("Late").status, 400);
    assert_eq!(host.store().issues.len(), 2);
    assert_eq!(host.store().trail.events.len(), 5);
}

#[test]
fn a_photo_of_a_task_is_stored_through_the_files_and_listed_without_its_content() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let add = "/daily-reports/photo-add";
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let photo = |task: &str, rest: &str| format!("{id}\n{task}\n{rest}");

    let file = ok(post(add, "member", &photo("t1", "wall.jpg\nJPEG")));
    assert_eq!(
        host.files.0.lock().unwrap().get(&format!("o1/{file}")).cloned(),
        Some(b"JPEG".to_vec())
    );
    assert_eq!(
        ok(post("/daily-reports/photos", "viewer", &id)),
        format!(r#"[{{"id":"{file}","task_id":"t1","name":"wall.jpg","size":4,"ext":{{}}}}]"#)
    );
    assert_eq!(host.store().files[0][2], text(&format!("daily_reports/{id}")));

    refused(
        post,
        &[
            (add, "owner", &photo("t9", "x.jpg\nJPEG"), 400),
            (add, "owner", &photo("t7", "x.jpg\nJPEG"), 404),
            (add, "owner", &photo("t1", "x.jpg"), 400),
            (add, "owner", &photo("t1", "\nJPEG"), 400),
            (add, "viewer", &photo("t1", "x.jpg\nJPEG"), 403),
            (add, "other", &photo("t1", "x.jpg\nJPEG"), 404),
            ("/daily-reports/photos", "other", &id, 404),
        ],
    );
    ok(post("/daily-reports/submit", "owner", &id));
    ok(post("/daily-reports/approve", "owner", &id));
    assert_eq!(post(add, "owner", &photo("t1", "late.jpg\nJPEG")).status, 400);
    assert_eq!(host.store().photos.len(), 1);
    assert_eq!(host.files.0.lock().unwrap().len(), 1);
    assert_eq!(host.store().reports[0][6], Value::Int(4));
    assert_eq!(host.store().trail.events.len(), 4);
}
