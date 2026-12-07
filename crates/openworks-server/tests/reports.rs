#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::env;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use openworks::{Caller, Files, Host, Openworks, Request, Response, Via};
use openworks_core::{Change, Fail, Hook, Id, Row, Tx, Value};
use openworks_db::{reports, versions};
use openworks_server::Store;

const SEED: [&str; 10] = [
    "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)",
    "insert into works.stages (org_id, stage_key, name, kind) values ($1, 'open', 'Open', 'open')",
    "insert into works.projects (org_id, project_id, name, stage_key) values ($1, 'p1', 'Plant', 'open')",
    "insert into works.jobs (org_id, job_id, project_id, number, status) values ($1, 'j1', 'p1', 'J-1', 'open'), ($1, 'j2', 'p1', 'J-2', 'open')",
    "insert into works.tasks (org_id, task_id, job_id, name, sort) values ($1, 't1', 'j1', 'Dig', 1), ($1, 't2', 'j1', 'Pour', 2)",
    "insert into works.workers (org_id, worker_id, name) values ($1, 'ada', 'Ada'), ($1, 'bo', 'Bo')",
    "insert into works.hour_kinds (org_id, kind_key, name, sort) values ($1, 'regular', 'Regular', 1), ($1, 'overtime', 'Overtime', 2)",
    "insert into works.daily_reports (org_id, report_id, job_id, day, number, version, deleted_at) values ($1, 'r6', 'j1', '2026-01-06', 'R-1', 1, null), ($1, 'r5', 'j1', '2026-01-05', 'R-2', 1, null), ($1, 'r7', 'j1', '2026-01-07', 'R-3', 1, 7), ($1, 'r8', 'j2', '2026-01-05', 'R-4', 1, null)",
    "insert into works.report_hours (org_id, report_id, worker_id, task_id, kind_key, hours) values ($1, 'r6', 'ada', 't1', 'regular', 800), ($1, 'r6', 'bo', 't2', 'regular', 400), ($1, 'r6', 'bo', 't2', 'overtime', 200), ($1, 'r5', 'ada', 't1', 'regular', 700), ($1, 'r7', 'ada', 't1', 'regular', 500), ($1, 'r8', 'ada', 't1', 'regular', 900)",
    "insert into works.report_progress (org_id, report_id, task_id, percent) values ($1, 'r6', 't2', 10), ($1, 'r6', 't1', 55)",
];

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

fn database_url() -> String {
    env::var("OPENWORKS_TEST_DATABASE_URL").expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to")
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_database_sums_a_job_s_hours_by_day_and_kind_without_deleted_reports_and_deletes_and_restores_one() {
    let (url, _alone) = (database_url(), alone());
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("reports-files");
    let store = Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let org = text(&(&store).id().0);
    let (summed, ran) = seed_and_run(&store, &org);
    assert_ran(&summed, &ran);
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_database_refuses_weather_that_overlaps_or_is_not_a_clock_time() {
    let (url, _alone) = (database_url(), alone());
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("weather-files");
    let store = &Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let org = text(&store.id().0);
    let weather = |starts: &str, ends: &str| [org.clone(), text("r6"), text(starts), text(ends), text("Rain")];
    store
        .transact(&mut |tx| {
            for statement in &SEED[..8] {
                tx.run(statement, std::slice::from_ref(&org))?;
            }
            tx.run(reports::ADD_WEATHER, &weather("07:00", "09:00"))?;
            tx.run(reports::ADD_WEATHER, &weather("09:00", "10:30"))?;
            Ok(())
        })
        .unwrap();

    let refused = [
        ("08:30", "11:00"),
        ("06:00", "07:30"),
        ("7:00", "08:00"),
        ("10:30", "24:00"),
    ]
    .map(|(starts, ends)| {
        store
            .transact(&mut |tx| tx.run(reports::ADD_WEATHER, &weather(starts, ends)).map(drop))
            .is_err()
    });

    assert_eq!(refused, [true; 4]);
    let mut kept = Vec::new();
    store
        .transact(&mut |tx| {
            kept = tx.run(reports::WEATHER, &[org.clone(), text("r6")])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(kept.len(), 2);
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_database_keeps_hours_times_and_lists_the_timed_lines_of_reports_not_deleted_on_the_days() {
    let (url, _alone) = (database_url(), alone());
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("shifts-files");
    let store = &Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let org = text(&store.id().0);
    let hours = |report: &str, worker: &str, times: [Value; 3]| -> Vec<Value> {
        let line = [
            org.clone(),
            text(report),
            text(worker),
            text("t1"),
            text("regular"),
            Value::Int(400),
        ];
        [line.as_slice(), &times].concat()
    };
    let timed = |starts: &str, ends: &str, rest: i64| [text(starts), text(ends), Value::Int(rest)];
    let typed = [Value::Null, Value::Null, Value::Int(0)];
    let mut shifts = Vec::new();
    let mut listed = Vec::new();
    store
        .transact(&mut |tx| {
            for statement in &SEED[..8] {
                tx.run(statement, std::slice::from_ref(&org))?;
            }
            tx.run(reports::ADD_HOURS, &hours("r5", "ada", timed("07:00", "15:00", 30)))?;
            tx.run(reports::ADD_HOURS, &hours("r8", "ada", timed("22:00", "06:00", 0)))?;
            tx.run(reports::ADD_HOURS, &hours("r7", "ada", timed("07:00", "15:00", 0)))?;
            tx.run(reports::ADD_HOURS, &hours("r6", "bo", typed.clone()))?;
            shifts = tx.run(reports::SHIFTS, &[org.clone(), text("2026-01-05"), text("2026-01-07")])?;
            listed = tx.run(reports::HOURS, &[org.clone(), text("r6")])?;
            Ok(())
        })
        .unwrap();

    let shift = |job: &str, starts: &str, ends: &str| -> Row {
        vec![text(job), text("ada"), text("2026-01-05"), text(starts), text(ends)]
    };
    assert_eq!(shifts, [shift("j1", "07:00", "15:00"), shift("j2", "22:00", "06:00")]);
    let untimed = [text("bo"), text("t1"), text("regular"), Value::Int(400)];
    assert_eq!(listed, [[untimed.as_slice(), &typed].concat()]);

    let refused = [
        [text("07:00"), Value::Null, Value::Int(0)],
        [text("7:00"), text("15:00"), Value::Int(0)],
        [text("07:00"), text("24:00"), Value::Int(0)],
        [text("07:00"), text("15:00"), Value::Int(-5)],
        [Value::Null, Value::Null, Value::Int(30)],
    ]
    .map(|times| {
        store
            .transact(&mut |tx| tx.run(reports::ADD_HOURS, &hours("r6", "ada", times.clone())).map(drop))
            .is_err()
    });
    assert_eq!(refused, [true; 5]);
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_migration_keeps_draft_submitted_and_approved_reports_and_deletes_voided_ones_once() {
    let (url, _alone) = (database_url(), alone());
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("migrated-files");
    let store = &Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let org = text(&store.id().0);
    let columns = [
        "alter table works.daily_reports add column status text",
        "alter table works.daily_reports add column void_reason text",
    ];
    let old = [
        "insert into works.daily_reports (org_id, report_id, job_id, day, number, status, void_reason, version) values ($1, 'r1', 'j1', '2026-01-01', 'R-1', 'draft', null, 1), ($1, 'r2', 'j1', '2026-01-02', 'R-2', 'submitted', null, 2), ($1, 'r3', 'j1', '2026-01-03', 'R-3', 'approved', null, 3), ($1, 'r4', 'j1', '2026-01-04', 'R-4', 'voided', 'Wrong day', 3), ($1, 'r5', 'j1', '2026-01-05', 'R-5', 'voided', null, 1)",
        "insert into works.record_versions (org_id, record, record_id, number, person_id, operation, at, restores, fields) values ($1, 'daily_reports', 'r4', 2, 'ada', 'daily_reports.submit', 40, null, ''), ($1, 'daily_reports', 'r4', 3, 'ada', 'daily_reports.void', 50, null, '')",
    ];
    let read = [
        "select report_id, version, deleted_at from works.daily_reports where org_id = $1 order by report_id",
        "select column_name from information_schema.columns where table_schema = 'works' and table_name = 'daily_reports' and column_name in ('status', 'void_reason', 'deleted_at')",
    ];
    let mut migrated = Vec::new();
    let undone = store.transact(&mut |tx| {
        for statement in columns {
            tx.run(statement, &[])?;
        }
        for statement in SEED[..7].iter().chain(&old) {
            tx.run(statement, std::slice::from_ref(&org))?;
        }
        openworks_db::migrate(tx)?;
        let once = tx.run(read[0], std::slice::from_ref(&org))?;
        openworks_db::migrate(tx)?;
        migrated = vec![
            once,
            tx.run(read[0], std::slice::from_ref(&org))?,
            tx.run(read[1], &[])?,
        ];
        Err(Fail::Invalid("undo the old columns".to_owned()))
    });
    assert_eq!(undone, Err(Fail::Invalid("undo the old columns".to_owned())));

    let report = |id: &str, version: i64, deleted: Value| -> Row { vec![text(id), Value::Int(version), deleted] };
    let reports = vec![
        report("r1", 1, Value::Null),
        report("r2", 2, Value::Null),
        report("r3", 3, Value::Null),
        report("r4", 3, Value::Int(50)),
        report("r5", 1, Value::Int(0)),
    ];
    assert_eq!(migrated, [reports.clone(), reports, vec![vec![text("deleted_at")]]]);
}

fn seed_and_run(store: &Store, org: &Value) -> (Vec<Row>, Vec<Vec<Row>>) {
    let mut summed = Vec::new();
    let mut ran: Vec<Vec<Row>> = Vec::new();
    store
        .transact(&mut |tx| {
            for statement in SEED {
                tx.run(statement, std::slice::from_ref(org))?;
            }
            summed = tx.run(reports::BY_DAY, &[org.clone(), text("j1")])?;
            let report = |id: &str| [org.clone(), text(id)];
            let at = [org.clone(), text("r5"), Value::Int(9)];
            ran = vec![
                tx.run(reports::BUMP, &report("r5"))?,
                tx.run(reports::BUMP, &report("r6"))?,
                tx.run(reports::PRINTED_HOURS, &report("r6"))?,
                tx.run(reports::PRINTED_PROGRESS, &report("r6"))?,
                tx.run(reports::DELETE, &at)?,
                tx.run(reports::DELETE, &at)?,
                tx.run(reports::LIST, &[org.clone(), text("j1")])?,
                tx.run(reports::SNAPSHOT, &report("r5"))?,
                tx.run(reports::RESTORE, &report("r5"))?,
                tx.run(reports::RESTORE, &report("r5"))?,
                tx.run(reports::GET, &report("r5"))?,
                tx.run(reports::FIND, &[org.clone(), text("j1"), text("2026-01-07")])?,
            ];
            ran.push(tx.run(
                reports::ADD_PLAN,
                &[org.clone(), text("r6"), text("t2"), text("Boards at gate B")],
            )?);
            ran.push(tx.run(reports::PLAN_NOTE, &[org.clone(), text("r6"), text("Crane at 08:00")])?);
            ran.push(tx.run(reports::PLAN, &report("r6"))?);
            ran.push(tx.run(reports::GET, &report("r6"))?);
            Ok(())
        })
        .unwrap();
    (summed, ran)
}

fn assert_ran(summed: &[Row], ran: &[Vec<Row>]) {
    let row = |id: &str, day: &str, kind: &str, hours: i64| -> Row {
        vec![text(id), text(day), text(kind), Value::Int(hours)]
    };
    assert_eq!(
        summed,
        [
            row("r5", "2026-01-05", "regular", 700),
            row("r6", "2026-01-06", "overtime", 200),
            row("r6", "2026-01-06", "regular", 1200),
        ]
    );
    let id = |id: &str| -> Vec<Row> { vec![vec![text(id)]] };
    let named = |worker: &str, task: &str, kind: &str, hours: i64| -> Row {
        vec![text(worker), text(task), text(kind), Value::Int(hours)]
    };
    let progress = |task: &str, percent: i64| -> Row { vec![text(task), Value::Int(percent)] };
    let report = |id: &str, day: &str, number: &str| -> Row {
        vec![text(id), text("j1"), text(day), text(number), Value::Int(2), text("")]
    };
    let deleted = |field: &str, keys: [Value; 3], value: &str| -> Row {
        [vec![text(field)], keys.to_vec(), vec![text(value)]].concat()
    };
    let none = || [Value::Null, Value::Null, Value::Null];
    let ada = || [text("ada"), text("t1"), text("regular")];
    let planned = vec![vec![
        text("r6"),
        text("j1"),
        text("2026-01-06"),
        text("R-1"),
        Value::Int(2),
        text("Crane at 08:00"),
        Value::Null,
    ]];
    let bumped = vec![vec![Value::Int(2)]];
    assert_eq!(
        ran,
        [
            bumped.clone(),
            bumped,
            vec![
                named("Ada", "Dig", "Regular", 800),
                named("Bo", "Pour", "Regular", 400),
                named("Bo", "Pour", "Overtime", 200),
            ],
            vec![progress("Dig", 55), progress("Pour", 10)],
            id("r5"),
            Vec::new(),
            vec![report("r6", "2026-01-06", "R-1")],
            vec![deleted("deleted", none(), "9"), deleted("hours", ada(), "700")],
            id("r5"),
            Vec::new(),
            vec![[report("r5", "2026-01-05", "R-2"), vec![Value::Null]].concat()],
            vec![vec![text("r7"), Value::Int(7)]],
            Vec::new(),
            Vec::new(),
            vec![vec![text("t2"), text("Boards at gate B")]],
            planned,
        ]
    );
}

struct Signed<'a>(&'a Store, Id);

impl Host for Signed<'_> {
    fn who(&self, _: &str) -> Option<Caller> {
        Some(Caller {
            person: Id("ada".to_owned()),
            email: "ada@o.test".to_owned(),
            org: self.1.clone(),
            via: Via::Person,
        })
    }

    fn transact(&self, work: &mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<(), Fail> {
        self.0.transact(work)
    }

    fn id(&self) -> Id {
        self.0.id()
    }

    fn now(&self) -> i64 {
        self.0.now()
    }

    fn files(&self) -> &dyn Files {
        self.0.files()
    }

    fn name(&self, key: &str) -> Option<String> {
        self.0.name(key)
    }
}

struct Holding(Sender<()>);

impl Hook for Holding {
    fn before_commit(&self, _: &Change) -> Result<(), Fail> {
        self.0
            .send(())
            .map_err(|_| Fail::Store("the second save is gone".to_owned()))
    }
}

fn set_hours(store: &Store, org: &Id, hook: Option<Holding>, hours: &str) -> Response {
    let mut openworks = Openworks::new(Signed(store, org.clone()));
    if let Some(hook) = hook {
        openworks = openworks.hook(hook);
    }
    openworks.build().unwrap().handle(&Request {
        path: "/daily-reports/set-hours".to_owned(),
        credential: "ada".to_owned(),
        idempotency_key: None,
        body: format!("r6\t1\nada\tt1\tregular\t{hours}"),
    })
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_save_racing_another_on_a_second_connection_waits_for_it_and_is_refused_as_stale_and_an_older_report_gets_its_baseline()
 {
    let (url, _alone) = (database_url(), alone());
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("kept-files");
    let store = Store::connect(&url, files.clone()).unwrap();
    store.migrate().unwrap();
    store.migrate().unwrap();
    let org = (&store).id();
    let member = "insert into works.members (org_id, email, person_id, role) values ($1, 'ada@o.test', 'ada', 'owner')";
    (&store)
        .transact(&mut |tx| {
            for statement in SEED[..8].iter().chain([&member]) {
                tx.run(statement, &[text(&org.0)])?;
            }
            Ok(())
        })
        .unwrap();

    let (held, released) = channel();
    let (first, second) = thread::scope(|scope| {
        let (url, files, org) = (&url, &files, &org);
        let racing = scope.spawn(move || {
            released.recv().unwrap();
            let other = Store::connect(url, files.clone()).unwrap();
            set_hours(&other, org, None, "400")
        });
        (
            set_hours(&store, org, Some(Holding(held)), "800"),
            racing.join().unwrap(),
        )
    });

    assert_eq!(first.status, 200, "{}", first.body);
    assert_eq!(
        (second.status, second.body.as_str()),
        (409, "changed since it was read: it is at version 2")
    );
    let mut kept = Vec::new();
    let mut hours = Vec::new();
    (&store)
        .transact(&mut |tx| {
            let report = [text(&org.0), text("r6")];
            kept = tx.run(versions::LIST, &[text(&org.0), text("daily_reports"), text("r6")])?;
            hours = tx.run(reports::HOURS, &report)?;
            Ok(())
        })
        .unwrap();
    let who: Vec<(Value, Value)> = kept.iter().map(|row| (row[1].clone(), row[2].clone())).collect();
    assert_eq!(who, [(Value::Int(1), Value::Null), (Value::Int(2), text("ada"))]);
    let hour = [
        text("ada"),
        text("t1"),
        text("regular"),
        Value::Int(800),
        Value::Null,
        Value::Null,
        Value::Int(0),
    ];
    assert_eq!(hours, [hour.to_vec()]);
}
