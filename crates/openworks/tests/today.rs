#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod memory;
#[expect(dead_code, reason = "Today changes no row")]
mod table;
mod window;

use memory::{ok, send};
use openworks::Openworks;
use openworks_core::{Fail, Row, Tx, Value};
use openworks_db::{approvals, jobs, reports, seats};
use table::{Trail, select, text};
use window::{booked, in_window};

#[derive(Clone)]
struct Store {
    jobs: Vec<Row>,
    members: Vec<(Value, Value)>,
    seats: Vec<Row>,
    days: Vec<Row>,
    reports: Vec<Row>,
    approvals: Vec<Row>,
    shifts: Vec<Row>,
    trail: Trail,
}

fn key(value: &Value) -> String {
    format!("{value:?}")
}

fn row(values: &[&str]) -> Row {
    values
        .iter()
        .map(|value| if *value == "-" { Value::Null } else { text(value) })
        .collect()
}

fn job(id: &str, project: &str, starts_on: &str, ends_on: &str) -> Row {
    let mut job = row(&[
        "o1", id, project, id, "open", "-", "-", "-", starts_on, ends_on, "-", "-", "", "-",
    ]);
    job[5] = Value::Int(1);
    job.push(Value::Int(1));
    job
}

impl Default for Store {
    fn default() -> Self {
        Self {
            jobs: vec![
                job("j0", "p1", "2026-01-01", "2026-01-09"),
                job("j1", "p1", "2026-01-05", "2026-01-09"),
                job("j2", "p2", "2026-01-07", "2026-01-12"),
                job("j3", "p1", "2026-02-02", "2026-02-06"),
            ],
            members: vec![(text("p1"), text("member")), (text("p1"), text("member:plan,approve"))],
            seats: vec![
                row(&["o1", "s0", "j0", "Hand", "-", "-"]),
                row(&["o1", "s1", "j1", "Lead", "ada", "-"]),
                row(&["o1", "s2", "j1", "Hand", "-", "-"]),
                row(&["o1", "s3", "j2", "Lead", "ada", "-"]),
                row(&["o1", "s4", "j3", "Hand", "-", "-"]),
            ],
            days: vec![row(&["o1", "s1", "2026-01-07"]), row(&["o1", "s3", "2026-01-07"])],
            reports: vec![
                row(&["o1", "r1", "j1", "2026-01-05", "draft"]),
                row(&["o1", "r2", "j2", "2026-01-06", "submitted"]),
                row(&["o1", "r3", "j1", "2026-01-04", "approved"]),
                row(&["o1", "r4", "j1", "2026-01-20", "draft"]),
            ],
            approvals: vec![
                row(&["o1", "a1", "site_visit", "j1", "ada", "", "-", "-"]),
                row(&["o1", "a2", "handover", "j2", "ada", "", "-", "-"]),
            ],
            shifts: Vec::new(),
            trail: Trail::default(),
        }
    }
}

impl Store {
    fn reaches(&self, job: &Value, person: &Value) -> bool {
        *person == Value::Null
            || self
                .jobs
                .iter()
                .find(|row| row[1] == *job)
                .is_some_and(|row| self.members.contains(&(row[2].clone(), person.clone())))
    }
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self.trail.run(sql, p) {
            return Ok(rows);
        }
        Ok(match sql {
            jobs::BOARD => select(&self.jobs, |job| in_window(job, p) && self.reaches(&job[1], &p[3])),
            seats::LIST => select(&self.seats, |seat| seat[0] == p[0] && seat[2] == p[1]),
            seats::BOOKED => booked(&self.days, &self.seats, |day, seat| {
                day[0] == p[0] && self.reaches(&seat[2], &p[3])
            }),
            reports::UNDECIDED => select(&self.reports, |report| {
                report[0] == p[0]
                    && [text("draft"), text("submitted")].contains(&report[4])
                    && key(&report[3]) <= key(&p[1])
                    && self.reaches(&report[2], &p[2])
            }),
            approvals::PENDING => select(&self.approvals, |approval| {
                approval[0] == p[0] && self.reaches(&approval[3], &p[1])
            }),
            approvals::KIND if [text("handover"), text("site_visit")].contains(&p[1]) => vec![vec![text("no")]],
            reports::SHIFTS => select(&self.shifts, |shift| {
                shift[0] == p[0] && key(&p[1]) <= key(&shift[3]) && key(&shift[3]) <= key(&p[2])
            }),
            _ => Vec::new(),
        })
    }
}

type TestHost = memory::TestHost<Store>;

const WEEK: &str = "2026-01-05\n2026-01-11";

#[test]
fn today_lists_the_starting_jobs_open_seats_and_clashes_the_reports_not_done_and_the_approvals_waiting() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let today = |credential: &str| ok(send(&openworks, "/today/get", credential, WEEK));

    let all = [
        "open_seat\tj1\t2026-01-05",
        "clash\tj1\t2026-01-05",
        "clash\tj2\t2026-01-07",
        "draft\tr1\t2026-01-05",
        "submitted\tr2\t2026-01-06",
        "approval\ta1\tsite_visit",
        "approval\ta2\thandover",
    ]
    .join("\n");
    assert_eq!(today("owner"), all);
    assert_eq!(today("manager"), all);
    assert_eq!(today("member"), "draft\tr1\t2026-01-05");
    let given = "open_seat\tj1\t2026-01-05\ndraft\tr1\t2026-01-05\napproval\ta1\tsite_visit";
    assert_eq!(today("member:plan,approve"), given);
    assert_eq!(today("viewer"), "");
    assert_eq!(today("other"), "");
    assert_eq!(host.store().trail.audits, 0);
    assert_eq!(host.store().trail.events.len(), 0);
}

#[test]
fn today_refuses_days_out_of_order_and_leaves_out_an_approval_of_no_known_kind() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();

    let backwards = send(&openworks, "/today/get", "owner", "2026-01-11\n2026-01-05");
    assert_eq!(backwards.status, 400, "{}", backwards.body);

    host.store()
        .approvals
        .push(row(&["o1", "a3", "gone", "j1", "ada", "", "-", "-"]));
    let today = ok(send(&openworks, "/today/get", "owner", WEEK));
    assert!(today.ends_with("approval\ta2\thandover"), "{today}");
}

#[test]
fn today_lists_a_clash_on_a_job_under_way_whose_worker_s_reported_hours_overlap_another_job_s() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let today = |credential: &str| ok(send(&openworks, "/today/get", credential, WEEK));
    host.store().shifts = vec![
        row(&["o1", "j0", "bo", "2026-01-08", "20:00", "02:00"]),
        row(&["o1", "j2", "bo", "2026-01-08", "23:00", "07:00"]),
        row(&["o1", "j1", "cy", "2026-01-08", "01:00", "09:00"]),
    ];

    let owner = today("owner");
    assert!(
        owner.contains("clash\tj2\t2026-01-07\nclash\tj0\t2026-01-08\ndraft"),
        "{owner}"
    );
    assert_eq!(owner.matches("clash\tj2").count(), 1, "{owner}");
    assert_eq!(today("member"), "draft\tr1\t2026-01-05");
    assert_eq!(
        today("member:plan,approve"),
        "open_seat\tj1\t2026-01-05\nclash\tj0\t2026-01-08\ndraft\tr1\t2026-01-05\napproval\ta1\tsite_visit"
    );
    assert_eq!(today("viewer"), "");
}
