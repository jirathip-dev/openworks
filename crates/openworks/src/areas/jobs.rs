use openworks_core::{
    Call, Date, Declaration, Fail, JobStatus, JobStep, Mount, Needs, Reach, Record, Right, Row, StageKind, Tx, Value,
    Who, Window, Word, WorkDays,
};
use openworks_db::jobs::{
    BUMP, DELETE as DELETE_SQL, GET as GET_SQL, LIST as LIST_SQL, MOVE, PLAN, REPORTED, RESTORE as RESTORE_SQL,
    SAVE as SAVE_SQL, SNAPSHOT,
};
use openworks_db::{orgs, projects, series, stages, versions};

use crate::clients::{changed, lines, org, stamp, unstamp};
use crate::job_versions::KEPT;
use crate::projects::{first, plain, project, reaching, record, records, reopened, text, unreported};
use crate::router::kept::read;
use crate::{Basis, Period, Series};

const NUMBERS: Series = Series {
    key: "jobs",
    pattern: "J-{period}-{n}",
    period: Period::Year,
};

/// Lists the jobs of the project with the body's id, as records of kind `jobs`.
pub const LIST: Declaration =
    openworks_core::list!("list", needs: Read, record: "jobs", queries: [projects::GET, LIST_SQL], list);

/// Reads the job with the body's id, as a page of one record of kind `jobs`.
pub const GET: Declaration = openworks_core::list!("get", needs: Read, record: "jobs", queries: [GET_SQL], get);

/// Saves a job from a tab-separated `id` and version-read line, then `at_site` (yes, or no for workshop work), `base_date`, `work_days` (ISO weekdays such as 1,2,3,4,5), `actual_start` and `remark` lines.
pub const SAVE: Declaration = openworks_core::write!(
    "save",
    right: Right::Plan,
    queries: [GET_SQL, SAVE_SQL, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    save,
);

/// Sets the planned window of a proposed or open job from a tab-separated `id` and version-read line, then `starts_on` and `ends_on` lines.
pub const RESCHEDULE: Declaration = openworks_core::write!(
    "reschedule",
    right: Right::Plan,
    queries: [GET_SQL, PLAN, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    reschedule,
);

/// Opens the proposed job with the body's id straight from the planner and answers its number.
pub const OPEN: Declaration = openworks_core::write!(
    "open",
    right: Right::Plan,
    queries: [GET_SQL, series::NEXT, orgs::UTC_OFFSET, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    open_planned,
);

/// Finishes an open job from `id` and `actual_end` lines.
pub const FINISH: Declaration = openworks_core::write!(
    "finish",
    right: Right::Plan,
    queries: [GET_SQL, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    finish,
);

/// Reopens the finished job with the body's id; a done project goes back to its company's first won stage.
pub const REOPEN: Declaration = openworks_core::write!(
    "reopen",
    right: Right::Plan,
    queries: [
        GET_SQL, MOVE, projects::GET, projects::MOVE, stages::GET, stages::LIST, BUMP, SNAPSHOT, versions::LATEST,
        versions::KEEP,
    ],
    reopen,
);

/// Cancels the open job with the body's id.
pub const CANCEL: Declaration = openworks_core::write!(
    "cancel",
    right: Right::Plan,
    queries: [GET_SQL, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    cancel,
)
.by_hand();

/// Takes the cancelled job with the body's id back to open.
pub const UNCANCEL: Declaration = openworks_core::write!(
    "uncancel",
    needs: Write,
    queries: [GET_SQL, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    uncancel,
);

/// Deletes the job with the body's id unless it has a report: no read finds it until restored.
pub const DELETE: Declaration =
    openworks_core::write!("delete", needs: Settings, queries: [REPORTED, DELETE_SQL], delete);

/// Restores the deleted job with the body's id unless its project is deleted.
pub const RESTORE: Declaration = openworks_core::write!("restore", needs: Settings, queries: [RESTORE_SQL], restore);

pub(crate) const FIELDS: [&str; 13] = [
    "project_id",
    "number",
    "status",
    "at_site",
    "base_date",
    "work_days",
    "planned_start",
    "planned_end",
    "actual_start",
    "actual_end",
    "remark",
    "finished_at",
    "version",
];

const PROJECT: usize = 1;
const NUMBER: usize = 2;
const STATUS: usize = 3;
const AT_SITE: usize = 4;
pub(crate) const PLANNED_START: usize = 7;
pub(crate) const PLANNED_END: usize = 8;
const ACTUAL_START: usize = 9;

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    project(who, tx, id, Word::Read)?;
    let rows = tx.run(LIST_SQL, &[org(who), text(id)])?;
    rows.into_iter().map(|row| record(row, &FIELDS)).collect()
}

fn get(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    Ok(vec![record(job(who, tx, body.trim(), Word::Read)?, &FIELDS)?])
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [line, at_site, base_date, work_days, actual_start, remark] = lines(call.body)?;
    let (id, read) = read(line)?;
    KEPT.keep(call, tx, id, Basis::Edit(read), &mut |tx| {
        let row = job(call.who, tx, id, Right::Plan)?;
        let at_site = match at_site {
            "yes" | "" => 1,
            "no" => 0,
            _ => return Err(Fail::Invalid("at_site is yes or no".to_owned())),
        };
        let work_days = match work_days {
            "" => Value::Null,
            days => text(
                &WorkDays::parse(days)
                    .ok_or_else(|| Fail::Invalid(format!("not ISO weekdays: {days}")))?
                    .to_string(),
            ),
        };
        saved(
            call,
            tx,
            &row,
            [
                Value::Int(at_site),
                day(base_date)?,
                work_days,
                day(actual_start)?,
                text(remark),
            ],
        )
    })?;
    Ok(id.to_owned())
}

pub(crate) fn saved(call: &Call, tx: &mut dyn Tx, row: &Row, values: [Value; 5]) -> Result<(), Fail> {
    let [at_site, base_date, work_days, actual_start, remark] = values;
    if row.get(ACTUAL_START) != Some(&actual_start) {
        step(row, JobStep::Record)?;
    }
    let params = [
        org(call.who),
        text(&plain(row.first())),
        at_site,
        base_date,
        work_days,
        actual_start,
        remark,
    ];
    changed(tx.run(SAVE_SQL, &params)?).map(drop)
}

fn reschedule(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [line, starts_on, ends_on] = lines(call.body)?;
    let (id, read) = read(line)?;
    KEPT.keep(call, tx, id, Basis::Edit(read), &mut |tx| {
        let row = job(call.who, tx, id, Right::Plan)?;
        let window = window(date(starts_on)?, date(ends_on)?)?;
        planned(
            call,
            tx,
            &row,
            [
                text(&window.starts_on().to_string()),
                text(&window.ends_on().to_string()),
            ],
        )
    })?;
    Ok(id.to_owned())
}

pub(crate) fn planned(call: &Call, tx: &mut dyn Tx, row: &Row, window: [Value; 2]) -> Result<(), Fail> {
    step(row, JobStep::Reschedule)?;
    let [starts_on, ends_on] = window;
    let params = [org(call.who), text(&plain(row.first())), starts_on, ends_on];
    changed(tx.run(PLAN, &params)?).map(drop)
}

fn open_planned(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let id = call.body.trim();
    stepped(call, tx, id, &mut |tx| {
        let row = job(call.who, tx, id, Right::Plan)?;
        open(call, tx, &row)
    })
}

fn stepped(
    call: &Call,
    tx: &mut dyn Tx,
    id: &str,
    work: &mut dyn FnMut(&mut dyn Tx) -> Result<String, Fail>,
) -> Result<String, Fail> {
    let mut answer = String::new();
    KEPT.keep(call, tx, id, Basis::Step, &mut |tx| {
        answer = work(tx)?;
        Ok(())
    })?;
    Ok(answer)
}

fn finish(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, actual_end] = lines(call.body)?;
    stepped(call, tx, id, &mut |tx| {
        let row = job(call.who, tx, id, Right::Plan)?;
        let to = step(&row, JobStep::Finish)?;
        let Some(Value::Text(started)) = row.get(ACTUAL_START) else {
            return Err(Fail::Invalid(
                "a job records its actual start before it finishes".to_owned(),
            ));
        };
        let ends_on = window(date(started)?, date(actual_end)?)?.ends_on();
        mark(call, tx, &row, to, text(&ends_on.to_string()), Value::Int(call.at))
    })
}

fn reopen(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let id = call.body.trim();
    stepped(call, tx, id, &mut |tx| {
        let row = job(call.who, tx, id, Right::Plan)?;
        let to = step(&row, JobStep::Reopen)?;
        let id = mark(call, tx, &row, to, Value::Null, Value::Null)?;
        reopened(call.who, tx, &plain(row.get(PROJECT)))?;
        Ok(id)
    })
}

fn cancel(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    moved(call, tx, JobStep::Cancel)
}

fn uncancel(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    moved(call, tx, JobStep::Uncancel)
}

fn moved(call: &Call, tx: &mut dyn Tx, by: JobStep) -> Result<String, Fail> {
    let id = call.body.trim();
    stepped(call, tx, id, &mut |tx| {
        let row = job(call.who, tx, id, Right::Plan)?;
        let to = step(&row, by)?;
        mark(call, tx, &row, to, Value::Null, Value::Null)
    })
}

fn delete(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    unreported(call, tx, REPORTED, "job")?;
    stamp(call, tx, DELETE_SQL)
}

fn restore(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    unstamp(call, tx, RESTORE_SQL)
}

pub(crate) fn follow(call: &Call, tx: &mut dyn Tx, project: &str, from: StageKind, to: StageKind) -> Result<(), Fail> {
    let jobs = tx.run(LIST_SQL, &[org(call.who), text(project)])?;
    for row in &jobs {
        let status = status(row)?;
        match (from, to, status) {
            (StageKind::Open, StageKind::Won, JobStatus::Proposed) => {
                stepped(call, tx, &plain(row.first()), &mut |tx| open(call, tx, row))?;
            }
            (StageKind::Won, StageKind::Open, JobStatus::Open) => {
                stepped(call, tx, &plain(row.first()), &mut |tx| {
                    mark(call, tx, row, step(row, JobStep::Unwin)?, Value::Null, Value::Null)
                })?;
            }
            (_, StageKind::Done, JobStatus::Proposed | JobStatus::Open) => {
                return Err(Fail::Invalid(
                    "a project is done once every job is finished or cancelled".to_owned(),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn open(call: &Call, tx: &mut dyn Tx, row: &Row) -> Result<String, Fail> {
    let to = step(row, JobStep::Open)?;
    if row.get(AT_SITE) != Some(&Value::Int(0)) && row.get(PLANNED_START) == Some(&Value::Null) {
        return Err(Fail::Invalid(format!(
            "job {} needs a planned window unless it is workshop work",
            plain(row.first())
        )));
    }
    let number = match row.get(NUMBER) {
        Some(Value::Text(number)) => number.clone(),
        _ => NUMBERS.next(call, tx)?,
    };
    let mut numbered = row.clone();
    if let Some(slot) = numbered.get_mut(NUMBER) {
        *slot = text(&number);
    }
    mark(call, tx, &numbered, to, Value::Null, Value::Null)?;
    Ok(number)
}

fn mark(
    call: &Call,
    tx: &mut dyn Tx,
    row: &Row,
    to: JobStatus,
    actual_end: Value,
    finished_at: Value,
) -> Result<String, Fail> {
    let number = row.get(NUMBER).cloned().unwrap_or(Value::Null);
    let params = [
        org(call.who),
        text(&plain(row.first())),
        text(to.name()),
        number,
        actual_end,
        finished_at,
    ];
    changed(tx.run(MOVE, &params)?)
}

pub(crate) fn step(row: &Row, step: JobStep) -> Result<JobStatus, Fail> {
    let from = status(row)?;
    from.after(step)
        .ok_or_else(|| Fail::Invalid(format!("a job that is {} cannot {}", from.name(), step.name())))
}

fn status(row: &Row) -> Result<JobStatus, Fail> {
    JobStatus::named(&plain(row.get(STATUS))).ok_or_else(|| Fail::Store("a job row holds no status".to_owned()))
}

pub(crate) fn job(who: &Who, tx: &mut dyn Tx, id: &str, needs: impl Into<Needs>) -> Result<Row, Fail> {
    first(tx.run(GET_SQL, &[org(who), text(id), reaching(who, needs)?])?)
}

pub(crate) fn of_job(
    who: &Who,
    tx: &mut dyn Tx,
    body: &str,
    sql: &'static str,
    fields: &[&'static str],
) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    job(who, tx, id, Word::Read)?;
    records(tx.run(sql, &[org(who), text(id)])?, fields)
}

pub(crate) fn window(starts_on: Date, ends_on: Date) -> Result<Window, Fail> {
    Window::new(starts_on, ends_on).ok_or_else(|| Fail::Invalid(format!("{ends_on} is before {starts_on}")))
}

pub(crate) fn date(day: &str) -> Result<Date, Fail> {
    Date::parse(day).ok_or_else(|| Fail::Invalid(format!("not a YYYY-MM-DD day: {day}")))
}

fn day(day: &str) -> Result<Value, Fail> {
    if day.is_empty() {
        Ok(Value::Null)
    } else {
        Ok(text(&date(day)?.to_string()))
    }
}

pub(crate) fn mount() -> Mount {
    Mount::new("/jobs", "jobs")
        .operation(&LIST, Reach::Org)
        .operation(&GET, Reach::Org)
        .operation(&SAVE, Reach::Org)
        .operation(&RESCHEDULE, Reach::Org)
        .operation(&OPEN, Reach::Org)
        .operation(&FINISH, Reach::Org)
        .operation(&REOPEN, Reach::Org)
        .operation(&CANCEL, Reach::Org)
        .operation(&UNCANCEL, Reach::Org)
        .operation(&DELETE, Reach::Org)
        .operation(&RESTORE, Reach::Org)
}
