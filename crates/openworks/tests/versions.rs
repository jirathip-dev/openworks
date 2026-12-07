#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod kept;
mod memory;
mod report_store;
mod table;

use std::cell::RefCell;
use std::rc::Rc;

use kept::{Versions, bump, job_snapshot};
use memory::{T0, ok, send};
use openworks::{Openworks, Response};
use openworks_core::{Change, Fail, Fields, Hook, Id, Row, Tx, Value, Version, diff};
use openworks_db::{jobs, series, versions};
use report_store::Store;
use table::{Trail, text};

type ReportHost = memory::TestHost<Store>;

#[derive(Clone)]
struct Jobs {
    rows: Vec<Row>,
    last: i64,
    trail: Trail,
    versions: Versions,
}

impl Default for Jobs {
    fn default() -> Self {
        let mut job: Row = ["o1", "j1", "p1"].map(text).to_vec();
        job.extend([Value::Null, text("proposed"), Value::Int(1)]);
        job.extend(vec![Value::Null; 6]);
        job.extend([text(""), Value::Null, Value::Int(3)]);
        Self {
            rows: vec![job],
            last: 0,
            trail: Trail::default(),
            versions: Versions::default(),
        }
    }
}

impl Tx for Jobs {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self.trail.run(sql, p).or_else(|| self.versions.run(sql, p)) {
            return Ok(rows);
        }
        if sql == series::NEXT {
            self.last += 1;
            return Ok(vec![vec![Value::Int(self.last)]]);
        }
        let Some(job) = self.rows.iter_mut().find(|row| p.len() > 1 && row[..2] == p[..2]) else {
            return Ok(Vec::new());
        };
        let id = vec![vec![job[1].clone()]];
        Ok(match sql {
            jobs::GET => vec![job[1..].to_vec()],
            jobs::REPORTED => vec![vec![text("r1")]],
            jobs::BUMP => bump(job, 14),
            jobs::SNAPSHOT => job_snapshot(job),
            jobs::SAVE => {
                job[5..8].clone_from_slice(&p[2..5]);
                job[10] = p[5].clone();
                job[12] = p[6].clone();
                id
            }
            jobs::PLAN => {
                job[8..10].clone_from_slice(&p[2..4]);
                id
            }
            jobs::MOVE => {
                job[4] = p[2].clone();
                job[3] = p[3].clone();
                job[11] = p[4].clone();
                job[13] = p[5].clone();
                id
            }
            _ => Vec::new(),
        })
    }
}

type JobHost = memory::TestHost<Jobs>;

type Seen = Rc<RefCell<Vec<(String, Vec<Version>)>>>;

#[derive(Clone, Default)]
struct Watch {
    seen: Seen,
    refuses: bool,
}

impl Hook for Watch {
    fn before_commit(&self, change: &Change) -> Result<(), Fail> {
        self.seen
            .borrow_mut()
            .push((change.operation.clone(), change.kept.clone()));
        if self.refuses {
            return Err(Fail::Invalid("refused".to_owned()));
        }
        Ok(())
    }
}

fn listed(number: i64, by: &str, at: i64, operation: &str, restores: &str) -> String {
    let quoted = |value: &str| {
        if value == "null" {
            value.to_owned()
        } else {
            format!("\"{value}\"")
        }
    };
    format!(
        r#"{{"id":"{number}","number":{number},"by":{},"at":{at},"operation":{},"restores":{restores},"ext":{{}}}}"#,
        quoted(by),
        quoted(operation)
    )
}

fn changed(field: &str, old: &str, new: &str, step: u8) -> String {
    let quoted = |value: &str| {
        if value == "null" {
            value.to_owned()
        } else {
            format!("\"{value}\"")
        }
    };
    format!(
        r#"{{"id":"{field}","old":{},"new":{},"step":{step},"ext":{{}}}}"#,
        quoted(old),
        quoted(new)
    )
}

fn page(items: &[String]) -> String {
    format!("[{}]", items.join(","))
}

fn kept_count(host: &ReportHost) -> usize {
    host.store().versions.0.len()
}

fn four_saves(host: &ReportHost, post: impl Fn(&str, &str, &str) -> Response) -> String {
    ok(post("/projects/hour-kind-save", "owner", "regular\nRegular\n1"));
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    host.set_clock(60_000);
    ok(post(
        "/daily-reports/set-hours",
        "owner",
        &format!("{id}\t1\nada\tt1\tregular\t\t07:00\t15:30\t30"),
    ));
    host.set_clock(120_000);
    let hours = format!("{id}\t2\nada\tt1\tregular\t750\nbo\tt2\tregular\t400");
    ok(post("/daily-reports/set-hours", "manager", &hours));
    ok(post(
        "/daily-reports/set-issues",
        "owner",
        &format!("{id}\t3\nGate locked"),
    ));
    id
}

#[test]
fn saving_a_report_n_times_keeps_n_versions_each_with_who_when_and_what_it_held_before() {
    let host = ReportHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);

    let id = four_saves(&host, post);

    assert_eq!(
        ok(post("/daily-reports/versions", "owner", &id)),
        page(&[
            listed(1, "owner", T0, "daily_reports.save", "null"),
            listed(2, "owner", T0 + 60_000, "daily_reports.set-hours", "null"),
            listed(3, "manager", T0 + 120_000, "daily_reports.set-hours", "null"),
            listed(4, "owner", T0 + 120_000, "daily_reports.set-issues", "null"),
        ])
    );
    let between = |from: &str, to: &str| ok(post("/daily-reports/diff", "owner", &format!("{id}\n{from}\n{to}")));
    assert_eq!(between("", "1"), page(&[changed("status", "null", "draft", 1)]));
    assert_eq!(
        between("1", "2"),
        page(&[
            changed("break/ada/t1/regular", "null", "30", 0),
            changed("ends/ada/t1/regular", "null", "15:30", 0),
            changed("hours/ada/t1/regular", "null", "800", 0),
            changed("starts/ada/t1/regular", "null", "07:00", 0),
        ])
    );
    assert_eq!(
        between("2", "3"),
        page(&[
            changed("break/ada/t1/regular", "30", "null", 0),
            changed("ends/ada/t1/regular", "15:30", "null", 0),
            changed("hours/ada/t1/regular", "800", "750", 0),
            changed("hours/bo/t2/regular", "null", "400", 0),
            changed("starts/ada/t1/regular", "07:00", "null", 0),
        ])
    );
    assert_eq!(
        between("3", "4"),
        page(&[changed("issues/1", "null", "Gate locked", 0)])
    );
    assert_eq!(between("4", "4"), "[]");
    assert_eq!(post("/daily-reports/diff", "owner", &format!("{id}\n1\n9")).status, 404);
}

#[test]
fn a_rollback_restores_what_was_entered_as_a_new_version_leaves_the_status_and_keeps_every_version_between() {
    let host = ReportHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = four_saves(&host, post);
    ok(post("/daily-reports/submit", "owner", &id));

    assert_eq!(ok(post("/daily-reports/rollback", "owner", &format!("{id}\t5\n2"))), id);

    let versions = ok(post("/daily-reports/versions", "owner", &id));
    assert_eq!(versions.matches(r#""number":"#).count(), 6, "{versions}");
    assert!(
        versions.contains(r#""number":3,"by":"manager""#) && versions.contains(r#""number":4,"by":"owner""#),
        "{versions}"
    );
    assert!(
        versions.ends_with(&format!(
            "{}]",
            listed(6, "owner", T0 + 120_000, "daily_reports.rollback", "2")
        )),
        "{versions}"
    );
    let between = |from: &str, to: &str| ok(post("/daily-reports/diff", "owner", &format!("{id}\n{from}\n{to}")));
    assert_eq!(between("2", "6"), page(&[changed("status", "draft", "submitted", 1)]));
    assert_eq!(
        ok(post("/daily-reports/hours", "owner", &id)),
        r#"[{"id":"ada","task_id":"t1","kind":"regular","hours":800,"starts":"07:00","ends":"15:30","break_minutes":30,"ext":{}}]"#
    );
    assert_eq!(ok(post("/daily-reports/issues", "owner", &id)), "[]");

    ok(post("/daily-reports/rollback", "owner", &format!("{id}\t6\n3")));
    assert_eq!(between("3", "7"), page(&[changed("status", "draft", "submitted", 1)]));
    assert_eq!(between("2", "6"), page(&[changed("status", "draft", "submitted", 1)]));
}

#[test]
fn a_stale_edit_or_rollback_is_refused_and_changes_nothing() {
    let host = ReportHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = four_saves(&host, post);
    let hours = host.store().hours.clone();

    let stale = post(
        "/daily-reports/set-hours",
        "owner",
        &format!("{id}\t3\nada\tt1\tregular\t100"),
    );
    assert_eq!(
        (stale.status, stale.body.as_str()),
        (409, "changed since it was read: it is at version 4")
    );
    assert_eq!(
        post("/daily-reports/rollback", "owner", &format!("{id}\t2\n1")).status,
        409
    );
    assert_eq!(
        post(
            "/daily-reports/set-hours",
            "owner",
            &format!("{id}\nada\tt1\tregular\t100")
        )
        .status,
        400
    );
    assert_eq!(
        post("/daily-reports/set-issues", "owner", &format!("{id}\tfour\nLate")).status,
        400
    );
    assert_eq!(
        post("/daily-reports/rollback", "owner", &format!("{id}\t4\n9")).status,
        404
    );
    assert_eq!(host.store().hours, hours);
    assert_eq!(kept_count(&host), 4);

    ok(post("/daily-reports/submit", "owner", &id));
    ok(post("/daily-reports/approve", "owner", &id));
    assert_eq!(
        post("/daily-reports/rollback", "owner", &format!("{id}\t6\n2")).body,
        format!("invalid: report {id} is approved and cannot be changed")
    );
    assert_eq!(host.store().hours, hours);
    assert_eq!(kept_count(&host), 6);
}

#[test]
fn versions_are_read_with_the_report_s_read_right_and_rolled_back_with_its_write_right() {
    let host = ReportHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let id = four_saves(&host, post);

    assert_eq!(post("/daily-reports/versions", "viewer", &id).status, 200);
    assert_eq!(
        post("/daily-reports/diff", "viewer", &format!("{id}\n1\n2")).status,
        200
    );
    assert_eq!(
        post("/daily-reports/rollback", "viewer", &format!("{id}\t4\n2")).status,
        403
    );
    for (path, body) in [
        ("/daily-reports/versions", id.clone()),
        ("/daily-reports/diff", format!("{id}\n1\n2")),
        ("/daily-reports/rollback", format!("{id}\t4\n2")),
    ] {
        assert_eq!(post(path, "other", &body).status, 404, "{path}");
    }
    assert_eq!(kept_count(&host), 4);
}

#[test]
fn a_hook_sees_a_rollback_as_it_sees_a_save_and_its_refusal_undoes_the_rollback_whole() {
    let host = ReportHost::default();
    let watch = Watch::default();
    let openworks = Openworks::new(&host).hook(watch.clone()).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    ok(post("/projects/hour-kind-save", "owner", "regular\nRegular\n1"));
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    ok(post(
        "/daily-reports/set-hours",
        "owner",
        &format!("{id}\t1\nada\tt1\tregular\t800"),
    ));
    ok(post(
        "/daily-reports/set-hours",
        "owner",
        &format!("{id}\t2\nada\tt1\tregular\t750"),
    ));
    ok(post("/daily-reports/rollback", "owner", &format!("{id}\t3\n2")));

    let seen = watch.seen.borrow().clone();
    let operations: Vec<&str> = seen.iter().map(|(operation, _)| operation.as_str()).collect();
    assert_eq!(
        operations,
        [
            "projects.hour-kind-save",
            "daily_reports.save",
            "daily_reports.set-hours",
            "daily_reports.set-hours",
            "daily_reports.rollback",
        ]
    );
    let hours = |hundredths: &str| {
        let mut fields = Fields::default();
        fields.set(&["status"], "draft");
        fields.set(&["hours", "ada", "t1", "regular"], hundredths);
        fields
    };
    let version = |number: i64, prior: Fields, fields: Fields| Version {
        record: "daily_reports",
        id: Id(id.clone()),
        number,
        prior,
        fields,
    };
    assert_eq!(seen[0].1, []);
    assert_eq!(seen[3].1, [version(3, hours("800"), hours("750"))]);
    assert_eq!(seen[4].1, [version(4, hours("750"), hours("800"))]);

    let veto = Watch {
        refuses: true,
        ..Watch::default()
    };
    let vetoed = Openworks::new(&host).hook(veto).build().unwrap();
    let refused = send(&vetoed, "/daily-reports/rollback", "owner", &format!("{id}\t4\n1"));
    assert_eq!((refused.status, refused.body.as_str()), (400, "invalid: refused"));
    assert_eq!(kept_count(&host), 4);
    assert_eq!(
        ok(post("/daily-reports/hours", "owner", &id)),
        r#"[{"id":"ada","task_id":"t1","kind":"regular","hours":800,"starts":null,"ends":null,"break_minutes":0,"ext":{}}]"#
    );
}

#[test]
fn a_job_keeps_each_save_from_a_baseline_of_what_it_held_and_rolls_back_under_its_own_steps() {
    let host = JobHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, body: &str| send(&openworks, path, "owner", body);

    ok(post("/jobs/save", "j1\t3\nno\n2026-01-05\n1,2,3\n\nGate"));
    host.set_clock(60_000);
    ok(post("/jobs/reschedule", "j1\t4\n2026-01-05\n2026-01-09"));
    ok(post("/jobs/save", "j1\t5\nno\n2026-01-05\n1,2,3\n\nGate code 12"));

    assert_eq!(
        ok(post("/jobs/versions", "j1")),
        page(&[
            listed(3, "null", 0, "null", "null").replace(r#""at":0"#, r#""at":null"#),
            listed(4, "owner", T0, "jobs.save", "null"),
            listed(5, "owner", T0 + 60_000, "jobs.reschedule", "null"),
            listed(6, "owner", T0 + 60_000, "jobs.save", "null"),
        ])
    );
    assert_eq!(
        ok(post("/jobs/diff", "j1\n3\n4")),
        page(&[
            changed("at_site", "1", "0", 0),
            changed("base_date", "null", "2026-01-05", 0),
            changed("remark", "", "Gate", 0),
            changed("work_days", "null", "1,2,3", 0),
        ])
    );
    assert_eq!(
        ok(post("/jobs/diff", "j1\n4\n5")),
        page(&[
            changed("planned_end", "null", "2026-01-09", 0),
            changed("planned_start", "null", "2026-01-05", 0),
        ])
    );

    assert_eq!(ok(post("/jobs/rollback", "j1\t6\n4")), "j1");
    assert_eq!(ok(post("/jobs/diff", "j1\n4\n7")), "[]");
    let stale = post("/jobs/save", "j1\t6\nyes\n\n\n\n");
    assert_eq!(
        (stale.status, stale.body.as_str()),
        (409, "changed since it was read: it is at version 7")
    );
    assert_eq!(post("/jobs/reschedule", "j1\n2026-01-05\n2026-01-09").status, 400);

    assert_eq!(ok(post("/jobs/open", "j1")), "J-2023-1");
    assert_eq!(
        ok(post("/jobs/diff", "j1\n7\n8")),
        page(&[
            changed("number", "null", "J-2023-1", 1),
            changed("status", "proposed", "open", 1),
        ])
    );
    let job = ok(post("/jobs/get", "j1"));
    assert!(
        job.contains(r#""planned_start":null"#) && job.contains(r#""remark":"Gate","finished_at":null,"version":8"#),
        "{job}"
    );
}

#[test]
fn a_job_with_a_report_cancels_and_uncancels_each_step_a_kept_version() {
    let host = JobHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, body: &str| send(&openworks, path, "owner", body);
    ok(post("/jobs/reschedule", "j1\t3\n2026-01-05\n2026-01-09"));
    ok(post("/jobs/open", "j1"));
    let delete = post("/jobs/delete", "j1");
    assert_eq!(
        (delete.status, delete.body.as_str()),
        (400, "invalid: job j1 has a report and cannot be deleted")
    );

    assert_eq!(ok(post("/jobs/cancel", "j1")), "j1");
    assert_eq!(ok(post("/jobs/uncancel", "j1")), "j1");

    assert_eq!(
        ok(post("/jobs/diff", "j1\n5\n6")),
        page(&[changed("status", "open", "cancelled", 1)])
    );
    assert_eq!(
        ok(post("/jobs/diff", "j1\n6\n7")),
        page(&[changed("status", "cancelled", "open", 1)])
    );
    let job = ok(post("/jobs/get", "j1"));
    assert!(
        job.contains(r#""status":"open""#) && job.contains(r#""version":7"#),
        "{job}"
    );
}

#[test]
fn every_operation_that_changes_a_kept_record_goes_through_the_keeper() {
    let kept: [(&str, &[&str]); 2] = [
        (
            "daily_reports",
            &[
                "report_hours",
                "report_progress",
                "report_weather",
                "report_issues",
                "report_photos",
            ],
        ),
        ("jobs", &[]),
    ];
    let changes = |sql: &str| {
        kept.iter().any(|(record, details)| {
            let main = [
                format!("update works.{record} "),
                format!("delete from works.{record} "),
            ];
            let detail = details.iter().flat_map(|table| {
                [
                    format!("update works.{table} "),
                    format!("delete from works.{table} "),
                    format!("insert into works.{table} "),
                ]
            });
            let deletes_only = sql.contains(" set deleted_at ");
            !deletes_only && main.into_iter().chain(detail).any(|write| sql.contains(&write))
        })
    };
    let mut unkept = Vec::new();
    for mount in openworks::mounts() {
        for (declaration, _) in mount.operations() {
            let queries = declaration.queries();
            let keeps = queries.contains(&versions::KEEP) || queries.contains(&versions::FORGET);
            if queries.iter().any(|sql| changes(sql)) && !keeps {
                unkept.push(mount.path(declaration));
            }
        }
    }

    assert_eq!(unkept, Vec::<String>::new());
    assert!(changes(openworks_db::reports::MOVE) && changes(openworks_db::jobs::SAVE));
}

#[test]
fn a_version_document_round_trips_any_text_and_a_diff_names_each_changed_field() {
    let mut fields = Fields::default();
    fields.set(&["hours", "a/b%c", "t\t1", "line\nbreak"], "800");
    fields.set(&["issues", "1"], "50% done\nthen rain\r\n\tend");
    fields.set(&["remark"], "");

    let document = fields.to_string();
    assert_eq!(Fields::parse(&document), Some(fields.clone()));
    assert_eq!(
        fields.rows("hours"),
        [(
            vec!["a/b%c".to_owned(), "t\t1".to_owned(), "line\nbreak".to_owned()],
            "800"
        )]
    );
    assert_eq!(fields.get("issues/1"), Some("50% done\nthen rain\r\n\tend"));
    assert_eq!(Fields::parse("no tab"), None);
    assert_eq!(Fields::parse("name\tbroken %4"), None);

    let mut old = Fields::default();
    let mut new = Fields::default();
    for (fields, values) in [
        (&mut old, [("a", "1"), ("b", "2"), ("c", "3")]),
        (&mut new, [("a", "1"), ("b", "5"), ("d", "4")]),
    ] {
        for (name, value) in values {
            fields.set(&[name], value);
        }
    }
    let named: Vec<(String, Option<String>, Option<String>)> = diff(&old, &new)
        .into_iter()
        .map(|changed| (changed.field, changed.old, changed.new))
        .collect();
    let some = |value: &str| Some(value.to_owned());
    assert_eq!(
        named,
        [
            ("b".to_owned(), some("2"), some("5")),
            ("c".to_owned(), some("3"), None),
            ("d".to_owned(), None, some("4")),
        ]
    );
    assert_eq!(diff(&old, &old), []);
}
