use std::collections::BTreeSet;

use openworks_core::{
    Call, Declaration, Fail, Mount, Reach, Record, ReportStatus, ReportStep, Row, Tx, Value, Who, Word, clock_minutes,
};
use openworks_db::reports::{
    ADD, ADD_HOURS, ADD_ISSUE, ADD_PHOTO, ADD_PROGRESS, ADD_WEATHER, BUMP, BY_DAY, CLEAR_HOURS, CLEAR_ISSUES,
    CLEAR_PHOTOS, CLEAR_PLAN, CLEAR_PROGRESS, CLEAR_WEATHER, DISCARD as DISCARD_SQL, FIND, GET, HOURS as HOURS_SQL,
    ISSUES as ISSUES_SQL, KIND, LIST as LIST_SQL, MOVE, PHOTOS as PHOTOS_SQL, PROGRESS as PROGRESS_SQL, SNAPSHOT,
    WEATHER as WEATHER_SQL,
};
use openworks_db::{attachments, jobs, orgs, series, tasks, versions, workers};

use crate::clients::{changed, lines, org};
use crate::jobs::{date, job, of_job};
use crate::projects::{first, plain, records, text};
use crate::report_versions::KEPT;
use crate::router::kept::read;
use crate::tasks::count;
use crate::{Basis, Period, Series};

const NUMBERS: Series = Series {
    key: "daily_reports",
    pattern: "R-{period}-{n}",
    period: Period::Year,
};

/// Lists the reports of the job with the body's id by day, as records of kind `daily_reports`.
pub const LIST: Declaration =
    openworks_core::list!("list", needs: Read, record: "daily_reports", queries: [jobs::GET, LIST_SQL], list);

/// Starts the report of an open job on a day from `job_id` and `day` lines, numbering it, or finds the one there is; answers its id.
pub const SAVE: Declaration = openworks_core::create!(
    "save",
    needs: Write,
    queries: [jobs::GET, FIND, series::NEXT, orgs::UTC_OFFSET, ADD, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    save,
);

/// Lists the hours of the report with the body's id, as records of kind `report_hours`.
pub const HOURS: Declaration =
    openworks_core::list!("hours", needs: Read, record: "report_hours", queries: [GET, jobs::GET, HOURS_SQL], hours);

/// Sets a report's hours from its tab-separated `id` and version-read line, then one line each of tab-separated `worker_id`, `task_id`, `kind`, `hours` (hundredths of an hour) and optionally `starts`, `ends` (`HH:MM`, an end before its start past midnight) and break minutes, which work the hours out; answers its id.
pub const SET_HOURS: Declaration = openworks_core::write!(
    "set-hours",
    needs: Write,
    queries: [
        GET, jobs::GET, workers::GET, tasks::GET, KIND, CLEAR_HOURS, ADD_HOURS, BUMP, SNAPSHOT, versions::LATEST,
        versions::KEEP,
    ],
    set_hours,
);

/// Lists the declared progress of the report with the body's id, as records of kind `report_progress`.
pub const PROGRESS: Declaration = openworks_core::list!(
    "progress",
    needs: Read,
    record: "report_progress",
    queries: [GET, jobs::GET, PROGRESS_SQL],
    progress,
);

/// Sets a report's declared progress from its tab-separated `id` and version-read line, then one line each of tab-separated `task_id` and `percent`; answers its id.
pub const SET_PROGRESS: Declaration = openworks_core::write!(
    "set-progress",
    needs: Write,
    queries: [
        GET, jobs::GET, tasks::GET, CLEAR_PROGRESS, ADD_PROGRESS, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP,
    ],
    set_progress,
);

/// Sums the hours of the job with the body's id by day and kind, voided reports left out, as records of kind `report_hours`.
pub const HOURS_BY_DAY: Declaration = openworks_core::list!(
    "hours-by-day",
    needs: Read,
    record: "report_hours",
    queries: [jobs::GET, BY_DAY],
    hours_by_day,
);

/// Lists the weather intervals of the report with the body's id by start, as records of kind `report_weather`.
pub const WEATHER: Declaration = openworks_core::list!(
    "weather",
    needs: Read,
    record: "report_weather",
    queries: [GET, jobs::GET, WEATHER_SQL],
    weather,
);

/// Sets a report's weather from its tab-separated `id` and version-read line, then one line each of tab-separated `starts`, `ends` (`HH:MM`, not overlapping) and `condition`; answers its id.
pub const SET_WEATHER: Declaration = openworks_core::write!(
    "set-weather",
    needs: Write,
    queries: [GET, jobs::GET, CLEAR_WEATHER, ADD_WEATHER, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    set_weather,
);

/// Lists the issues the report with the body's id raised, in order, as records of kind `report_issues`.
pub const ISSUES: Declaration = openworks_core::list!(
    "issues",
    needs: Read,
    record: "report_issues",
    queries: [GET, jobs::GET, ISSUES_SQL],
    issues,
);

/// Sets the issues a report raises from its tab-separated `id` and version-read line, then one issue a line; the planner's board shows them on the report's day; answers its id.
pub const SET_ISSUES: Declaration = openworks_core::write!(
    "set-issues",
    needs: Write,
    queries: [GET, jobs::GET, CLEAR_ISSUES, ADD_ISSUE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    set_issues,
);

/// Lists the photos of the report with the body's id, as records of kind `report_photos` with their task, name and size; never their content.
pub const PHOTOS: Declaration = openworks_core::list!(
    "photos",
    needs: Read,
    record: "report_photos",
    queries: [GET, jobs::GET, PHOTOS_SQL],
    photos,
);

/// Stores a photo of a task through the host's files; the body is the report id, the task id, the name, then the content, a line each; answers the file's id.
pub const PHOTO_ADD: Declaration = openworks_core::create!(
    "photo-add",
    needs: Write,
    queries: [
        GET, jobs::GET, tasks::GET, attachments::ADD, ADD_PHOTO, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP,
    ],
    photo_add,
)
.by_hand();

/// Submits the draft report with the body's id; answers its id.
pub const SUBMIT: Declaration = openworks_core::write!(
    "submit",
    needs: Write,
    queries: [GET, jobs::GET, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    submit,
);

/// Approves the submitted report with the body's id, so it no longer changes; answers its id.
pub const APPROVE: Declaration = openworks_core::write!(
    "approve",
    right: openworks_core::Right::Approve,
    queries: [GET, jobs::GET, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    approve,
);

/// Reopens the approved report with the body's id, back to submitted; answers its id.
pub const REOPEN: Declaration = openworks_core::write!(
    "reopen",
    right: openworks_core::Right::Approve,
    queries: [GET, jobs::GET, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    reopen,
);

/// Voids the submitted report with its `id` line, for the reason on the next, leaving its hours out of the job's sums; answers its id.
pub const VOID: Declaration = openworks_core::write!(
    "void",
    right: openworks_core::Right::Approve,
    queries: [GET, jobs::GET, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    void,
)
.by_hand();

/// Restores the voided report with the body's id, back to submitted; answers its id.
pub const RESTORE: Declaration = openworks_core::write!(
    "restore",
    right: openworks_core::Right::Approve,
    queries: [GET, jobs::GET, MOVE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    restore,
);

/// Deletes the draft report with the body's id with its hours, progress, weather, issues, photos and plan; the photos' files stay; answers its id.
pub const DISCARD: Declaration = openworks_core::write!(
    "discard",
    needs: Write,
    queries: [
        GET, jobs::GET, CLEAR_HOURS, CLEAR_PROGRESS, CLEAR_WEATHER, CLEAR_ISSUES, CLEAR_PHOTOS, CLEAR_PLAN, DISCARD_SQL,
        versions::FORGET,
    ],
    discard,
)
.by_hand();

const FIELDS: [&str; 7] = [
    "job_id",
    "day",
    "number",
    "status",
    "version",
    "void_reason",
    "plan_note",
];

const JOB: usize = 1;
const STATUS: usize = 4;
const JOB_STATUS: usize = 3;

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    of_job(who, tx, body, LIST_SQL, &FIELDS)
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [job_id, day] = lines(call.body)?;
    let row = job(who, tx, job_id, Word::Write)?;
    if plain(row.get(JOB_STATUS)) != "open" {
        return Err(Fail::Invalid(format!("job {job_id} is not open")));
    }
    let day = date(day)?.to_string();
    if let Ok(id) = changed(tx.run(FIND, &[org(who), text(job_id), text(&day)])?) {
        return Ok(id);
    }
    let number = NUMBERS.next(call, tx)?;
    let id = (call.fresh)().0;
    let params = [org(who), text(&id), text(job_id), text(&day), text(&number)];
    KEPT.keep(call, tx, &id, Basis::New, &mut |tx| tx.run(ADD, &params).map(drop))?;
    Ok(id)
}

fn hours(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    report(who, tx, id, Word::Read)?;
    records(
        tx.run(HOURS_SQL, &[org(who), text(id)])?,
        &["task_id", "kind", "hours", "starts", "ends", "break_minutes"],
    )
}

fn set_hours(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    edited(call, tx, hours_set)
}

fn hours_set(who: &Who, tx: &mut dyn Tx, id: &str, body: &str) -> Result<(), Fail> {
    let job_id = editable(who, tx, id)?;
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for line in body.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let padded = line.to_owned() + &"\t".repeat(7_usize.saturating_sub(line.split('\t').count()));
        let [worker, task, kind, typed, starts, ends, rest] = fields(&padded)?;
        if !seen.insert(format!("{worker}\t{task}\t{kind}")) {
            return Err(Fail::Invalid(format!("{worker} has two lines of {kind} on {task}")));
        }
        first(tx.run(workers::GET, &[org(who), text(worker)])?)?;
        on_job(who, tx, task, &job_id)?;
        first(tx.run(KIND, &[org(who), text(kind)])?)?;
        let timed = match (starts.is_empty(), ends.is_empty()) {
            (true, true) if rest.is_empty() => [reported(typed)?, Value::Null, Value::Null, Value::Int(0)],
            (false, false) => crate::board::worked(typed, starts, ends, rest)?,
            _ => {
                return Err(Fail::Invalid(format!(
                    "a line has a start and an end, or neither: {line}"
                )));
            }
        };
        rows.push([[text(worker), text(task), text(kind)].as_slice(), &timed].concat());
    }
    tx.run(CLEAR_HOURS, &[org(who), text(id)])?;
    rows.into_iter().try_for_each(|row| {
        tx.run(ADD_HOURS, &[[org(who), text(id)].as_slice(), &row].concat())
            .map(drop)
    })
}

fn progress(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    report(who, tx, id, Word::Read)?;
    records(tx.run(PROGRESS_SQL, &[org(who), text(id)])?, &["percent"])
}

fn set_progress(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    edited(call, tx, progress_set)
}

fn progress_set(who: &Who, tx: &mut dyn Tx, id: &str, body: &str) -> Result<(), Fail> {
    let job_id = editable(who, tx, id)?;
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for line in body.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let [task, percent] = fields(line)?;
        if !seen.insert(task) {
            return Err(Fail::Invalid(format!("{task} has two lines of progress")));
        }
        on_job(who, tx, task, &job_id)?;
        let percent = count("percent", percent)?;
        if percent > 100 {
            return Err(Fail::Invalid(format!("percent is at most 100, not {percent}")));
        }
        rows.push((text(task), Value::Int(percent)));
    }
    tx.run(CLEAR_PROGRESS, &[org(who), text(id)])?;
    for (task, percent) in rows {
        tx.run(ADD_PROGRESS, &[org(who), text(id), task, percent])?;
    }
    Ok(())
}

fn weather(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    report(who, tx, id, Word::Read)?;
    records(tx.run(WEATHER_SQL, &[org(who), text(id)])?, &["ends", "condition"])
}

fn set_weather(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    edited(call, tx, weather_set)
}

fn weather_set(who: &Who, tx: &mut dyn Tx, id: &str, body: &str) -> Result<(), Fail> {
    editable(who, tx, id)?;
    let mut intervals = Vec::new();
    for line in body.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let [starts, ends, condition] = fields(line)?;
        let (starts, ends) = (clock(starts)?, clock(ends)?);
        if starts >= ends || condition.is_empty() {
            return Err(Fail::Invalid(format!(
                "weather is a start before its end and a condition: {line}"
            )));
        }
        intervals.push((starts, ends, condition));
    }
    intervals.sort();
    if let Some((before, after)) = intervals.iter().zip(intervals.iter().skip(1)).find(|(a, b)| a.1 > b.0) {
        return Err(Fail::Invalid(format!("weather from {} overlaps {}", after.0, before.0)));
    }
    tx.run(CLEAR_WEATHER, &[org(who), text(id)])?;
    for (starts, ends, condition) in intervals {
        tx.run(
            ADD_WEATHER,
            &[org(who), text(id), text(&starts), text(&ends), text(condition)],
        )?;
    }
    Ok(())
}

fn clock(time: &str) -> Result<String, Fail> {
    clock_minutes(time)
        .map(|_| time.to_owned())
        .ok_or_else(|| Fail::Invalid(format!("not an HH:MM time: {time}")))
}

fn issues(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    report(who, tx, id, Word::Read)?;
    records(tx.run(ISSUES_SQL, &[org(who), text(id)])?, &["body"])
}

fn set_issues(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    edited(call, tx, issues_set)
}

fn issues_set(who: &Who, tx: &mut dyn Tx, id: &str, body: &str) -> Result<(), Fail> {
    editable(who, tx, id)?;
    tx.run(CLEAR_ISSUES, &[org(who), text(id)])?;
    let raised = body.lines().map(str::trim).filter(|line| !line.is_empty());
    for (line, issue) in (1..).zip(raised) {
        tx.run(ADD_ISSUE, &[org(who), text(id), Value::Int(line), text(issue)])?;
    }
    Ok(())
}

fn photos(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    report(who, tx, id, Word::Read)?;
    records(tx.run(PHOTOS_SQL, &[org(who), text(id)])?, &["task_id", "name", "size"])
}

fn photo_add(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut parts = call.body.splitn(4, '\n');
    let (Some(id), Some(task), Some(name), Some(content)) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Fail::Invalid(
            "a photo needs a report, a task, a name and its content".to_owned(),
        ));
    };
    let (id, task) = (id.trim(), task.trim());
    let mut file = String::new();
    KEPT.keep(call, tx, id, Basis::Step, &mut |tx| {
        let job_id = editable(who, tx, id)?;
        on_job(who, tx, task, &job_id)?;
        file = crate::files::store(
            call,
            tx,
            &format!("daily_reports/{id}"),
            name.trim(),
            content.as_bytes(),
        )?;
        tx.run(ADD_PHOTO, &[org(who), text(&file), text(id), text(task)])
            .map(drop)
    })?;
    Ok(file)
}

fn hours_by_day(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    of_job(who, tx, body, BY_DAY, &["day", "kind", "hours"])
}

fn submit(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    moved(call, tx, call.body, ReportStep::Submit, Value::Null)
}

fn approve(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    moved(call, tx, call.body, ReportStep::Approve, Value::Null)
}

fn reopen(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    moved(call, tx, call.body, ReportStep::Reopen, Value::Null)
}

fn void(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, reason] = lines(call.body)?;
    if reason.is_empty() {
        return Err(Fail::Invalid("a report is voided with a reason".to_owned()));
    }
    moved(call, tx, id, ReportStep::Void, text(reason))
}

fn restore(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    moved(call, tx, call.body, ReportStep::Restore, Value::Null)
}

fn moved(call: &Call, tx: &mut dyn Tx, id: &str, step: ReportStep, reason: Value) -> Result<String, Fail> {
    let id = id.trim();
    let from = status(&report(call.who, tx, id, step.needs())?)?;
    let to = after(id, from, step)?;
    let params = [org(call.who), text(id), text(to.name()), text(from.name()), reason];
    KEPT.keep(call, tx, id, Basis::Step, &mut |tx| {
        changed(tx.run(MOVE, &params)?).map(drop)
    })?;
    Ok(id.to_owned())
}

pub(crate) fn edited(
    call: &Call,
    tx: &mut dyn Tx,
    set: fn(&Who, &mut dyn Tx, &str, &str) -> Result<(), Fail>,
) -> Result<String, Fail> {
    let (line, body) = call.body.split_once('\n').unwrap_or((call.body, ""));
    let (id, read) = read(line)?;
    KEPT.keep(call, tx, id, Basis::Edit(read), &mut |tx| set(call.who, tx, id, body))?;
    Ok(id.to_owned())
}

fn discard(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let from = status(&report(who, tx, id, Word::Write)?)?;
    if !from.discards() {
        return Err(Fail::Invalid(format!(
            "report {id} is {} and cannot be discarded",
            from.name()
        )));
    }
    for clear in [
        CLEAR_HOURS,
        CLEAR_PROGRESS,
        CLEAR_WEATHER,
        CLEAR_ISSUES,
        CLEAR_PHOTOS,
        CLEAR_PLAN,
    ] {
        tx.run(clear, &[org(who), text(id)])?;
    }
    tx.run(versions::FORGET, &[org(who), text(KEPT.record), text(id)])?;
    changed(tx.run(DISCARD_SQL, &[org(who), text(id)])?)
}

fn status(row: &Row) -> Result<ReportStatus, Fail> {
    let name = plain(row.get(STATUS));
    ReportStatus::named(&name).ok_or_else(|| Fail::Store(format!("a report row holds no status but {name}")))
}

fn after(id: &str, from: ReportStatus, step: ReportStep) -> Result<ReportStatus, Fail> {
    from.after(step)
        .ok_or_else(|| Fail::Invalid(format!("report {id} is {} and cannot be {}", from.name(), step.name())))
}

pub(crate) fn report(
    who: &Who,
    tx: &mut dyn Tx,
    id: &str,
    needs: impl Into<openworks_core::Needs>,
) -> Result<Row, Fail> {
    let row = first(tx.run(GET, &[org(who), text(id)])?)?;
    job(who, tx, &plain(row.get(JOB)), needs)?;
    Ok(row)
}

pub(crate) fn editable(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<String, Fail> {
    let row = report(who, tx, id, Word::Write)?;
    after(id, status(&row)?, ReportStep::Edit)?;
    Ok(plain(row.get(JOB)))
}

pub(crate) fn on_job(who: &Who, tx: &mut dyn Tx, task: &str, job_id: &str) -> Result<(), Fail> {
    let row = crate::tasks::task(who, tx, task, Word::Write)?;
    if plain(row.get(crate::tasks::JOB_ID)) == job_id {
        Ok(())
    } else {
        Err(Fail::Invalid(format!("task {task} is not on job {job_id}")))
    }
}

fn fields<const N: usize>(line: &str) -> Result<[&str; N], Fail> {
    let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
    fields
        .try_into()
        .map_err(|_| Fail::Invalid(format!("a line is {N} tab-separated fields: {line}")))
}

fn reported(hours: &str) -> Result<Value, Fail> {
    match count("hours", hours)? {
        0 => Err(Fail::Invalid("hours are more than none".to_owned())),
        hours => Ok(Value::Int(hours)),
    }
}

pub(crate) fn mount() -> Mount {
    Mount::new("/daily-reports", "daily_reports")
        .operation(&LIST, Reach::Org)
        .operation(&SAVE, Reach::Org)
        .operation(&HOURS, Reach::Org)
        .operation(&SET_HOURS, Reach::Org)
        .operation(&PROGRESS, Reach::Org)
        .operation(&SET_PROGRESS, Reach::Org)
        .operation(&HOURS_BY_DAY, Reach::Org)
        .operation(&WEATHER, Reach::Org)
        .operation(&SET_WEATHER, Reach::Org)
        .operation(&ISSUES, Reach::Org)
        .operation(&SET_ISSUES, Reach::Org)
        .operation(&PHOTOS, Reach::Org)
        .operation(&PHOTO_ADD, Reach::Org)
        .operation(&SUBMIT, Reach::Org)
        .operation(&APPROVE, Reach::Org)
        .operation(&REOPEN, Reach::Org)
        .operation(&VOID, Reach::Org)
        .operation(&RESTORE, Reach::Org)
        .operation(&DISCARD, Reach::Org)
}
