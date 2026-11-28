#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::env;
use std::path::PathBuf;

use openworks::Host;
use openworks_core::{Row, Value};
use openworks_db::reports;
use openworks_server::Store;

const SEED: [&str; 9] = [
    "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)",
    "insert into works.stages (org_id, stage_key, name, kind) values ($1, 'open', 'Open', 'open')",
    "insert into works.projects (org_id, project_id, name, stage_key) values ($1, 'p1', 'Plant', 'open')",
    "insert into works.jobs (org_id, job_id, project_id, number, status) values ($1, 'j1', 'p1', 'J-1', 'open'), ($1, 'j2', 'p1', 'J-2', 'open')",
    "insert into works.tasks (org_id, task_id, job_id, name, sort) values ($1, 't1', 'j1', 'Dig', 1), ($1, 't2', 'j1', 'Pour', 2)",
    "insert into works.workers (org_id, worker_id, name) values ($1, 'ada', 'Ada'), ($1, 'bo', 'Bo')",
    "insert into works.hour_kinds (org_id, kind_key, name, sort) values ($1, 'regular', 'Regular', 1), ($1, 'overtime', 'Overtime', 2)",
    "insert into works.daily_reports (org_id, report_id, job_id, day, number, status, version) values ($1, 'r6', 'j1', '2026-01-06', 'R-1', 'draft', 1), ($1, 'r5', 'j1', '2026-01-05', 'R-2', 'approved', 1), ($1, 'r7', 'j1', '2026-01-07', 'R-3', 'voided', 1), ($1, 'r8', 'j2', '2026-01-05', 'R-4', 'draft', 1)",
    "insert into works.report_hours (org_id, report_id, worker_id, task_id, kind_key, hours) values ($1, 'r6', 'ada', 't1', 'regular', 800), ($1, 'r6', 'bo', 't2', 'regular', 400), ($1, 'r6', 'bo', 't2', 'overtime', 200), ($1, 'r5', 'ada', 't1', 'regular', 700), ($1, 'r7', 'ada', 't1', 'regular', 500), ($1, 'r8', 'ada', 't1', 'regular', 900)",
];

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

#[test]
fn the_database_sums_a_job_s_hours_by_day_and_kind_without_voided_reports() {
    let Ok(url) = env::var("OPENWORKS_TEST_DATABASE_URL") else {
        return;
    };
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("reports-files");
    let store = Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let org = text(&(&store).id().0);

    let mut summed = Vec::new();
    (&store)
        .transact(&mut |tx| {
            for statement in SEED {
                tx.run(statement, std::slice::from_ref(&org))?;
            }
            summed = tx.run(reports::BY_DAY, &[org.clone(), text("j1")])?;
            Ok(())
        })
        .unwrap();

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
}
