use openworks_core::{Call, Declaration, Fail, Fields, Mount, Reach, Record, Tx, Value, Who, Word};
use openworks_db::jobs::{BUMP, GET as GET_SQL, PLAN, SAVE as SAVE_SQL, SNAPSHOT};
use openworks_db::versions;

use crate::Kept;
use crate::clients::lines;
use crate::jobs::{PLANNED_END, PLANNED_START, job, planned, saved};
use crate::projects::text;
use crate::router::kept::{number, read};

pub(crate) const KEPT: Kept = Kept {
    record: "jobs",
    bump: BUMP,
    snapshot: SNAPSHOT,
    steps: &["status", "number", "actual_end", "finished_at"],
    restore,
};

/// Lists the kept versions of the job with the body's id by number, as records of kind `record_versions`.
pub const VERSIONS: Declaration = openworks_core::list!(
    "versions",
    needs: Read,
    record: "record_versions",
    queries: [GET_SQL, versions::LIST],
    list,
);

/// Names each field that differs between two kept versions of a job from `id`, `from` (empty for none) and `to` lines, as records of kind `version_changes`.
pub const DIFF: Declaration = openworks_core::list!(
    "diff",
    needs: Read,
    record: "version_changes",
    queries: [GET_SQL, versions::GET],
    diff,
);

/// Puts back what was entered at an earlier version of a job, from a tab-separated `id` and version-read line, then the version to restore; answers its id.
pub const ROLLBACK: Declaration = openworks_core::write!(
    "rollback",
    needs: Write,
    queries: [GET_SQL, versions::GET, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP, PLAN, SAVE_SQL],
    rollback,
);

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    job(who, tx, id, Word::Read)?;
    KEPT.list(who, tx, id)
}

fn diff(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let [id, from, to] = lines(body)?;
    job(who, tx, id, Word::Read)?;
    let from = if from.is_empty() { None } else { Some(number(from)?) };
    KEPT.diff(who, tx, id, from, number(to)?)
}

fn rollback(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [line, to] = lines(call.body)?;
    let (id, read) = read(line)?;
    job(call.who, tx, id, Word::Write)?;
    KEPT.rollback(call, tx, id, read, number(to)?)
}

fn restore(call: &Call, tx: &mut dyn Tx, id: &str, fields: &Fields) -> Result<(), Fail> {
    let row = job(call.who, tx, id, Word::Write)?;
    let field = |name: &str| fields.get(name).map_or(Value::Null, text);
    let window = [field("planned_start"), field("planned_end")];
    if row.get(PLANNED_START..=PLANNED_END) != Some(window.as_slice()) {
        planned(call, tx, &row, window)?;
    }
    let at_site = fields.get("at_site").unwrap_or("1");
    let at_site = at_site
        .parse()
        .map_err(|_| Fail::Store(format!("a kept job holds at_site {at_site}")))?;
    let actual_start = field("actual_start");
    let remark = text(fields.get("remark").unwrap_or_default());
    let values = [
        Value::Int(at_site),
        field("base_date"),
        field("work_days"),
        actual_start,
        remark,
    ];
    saved(call, tx, &row, values)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/jobs", "jobs")
        .operation(&VERSIONS, Reach::Org)
        .operation(&DIFF, Reach::Org)
        .operation(&ROLLBACK, Reach::Org)
}
