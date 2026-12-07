use openworks_core::{Call, Date, Declaration, Fail, Mount, Planned, Reach, Record, Row, Tx, Value, Who, Window, Word};
use openworks_db::reports::{ADD_PLAN, BUMP, CLEAR_PLAN, GET, PLAN as PLAN_SQL, PLAN_NOTE, SNAPSHOT};
use openworks_db::{jobs, tasks, versions};

use crate::clients::org;
use crate::jobs::job;
use crate::projects::{plain, records, text};
use crate::report_print::int;
use crate::reports::{editable, edited, on_job, report};
use crate::router::print::{Field, Fields, shown};

/// Lists the job's live tasks in planner order, and any archived one the report with the body's id plans next, as records of kind `report_plan`: name, first and last planned day, when that is from the report's work day, and the note, null on a task it does not plan next.
pub const PLAN: Declaration = openworks_core::list!(
    "plan",
    needs: Read,
    record: "report_plan",
    queries: [GET, jobs::GET, tasks::LIST, PLAN_SQL],
    plan,
);

/// Sets what a report plans next from a tab-separated `id` and version-read line, the note for the whole plan on the next, then one line each of tab-separated `task_id` and its optional note; a task left out loses its note; answers its id.
pub const SET_PLAN: Declaration = openworks_core::write!(
    "set-plan",
    needs: Write,
    queries: [GET, jobs::GET, tasks::GET, CLEAR_PLAN, ADD_PLAN, PLAN_NOTE, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP],
    set_plan,
);

const JOB: usize = 1;
const DAY: usize = 2;
const PLAN_NOTE_AT: usize = 5;
const JOB_STARTS: usize = 7;
const TASK_NAME: usize = 3;
const TASK_OFFSET: usize = 5;
const TASK_DAYS: usize = 6;
const TASK_ARCHIVED: usize = 11;

fn plan(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let row = report(who, tx, body.trim(), Word::Read)?;
    let job = job(who, tx, &plain(row.get(JOB)), Word::Read)?;
    let rows = planning(who, tx, &row, &job)?
        .into_iter()
        .filter(|line| line.task.get(TASK_ARCHIVED) == Some(&Value::Null) || line.note.is_some())
        .map(|line| {
            let day = |day: Option<Date>| day.map_or(Value::Null, |day| text(&day.to_string()));
            vec![
                line.task.first().cloned().unwrap_or(Value::Null),
                line.task.get(TASK_NAME).cloned().unwrap_or(Value::Null),
                day(line.days.map(Window::starts_on)),
                day(line.days.map(Window::ends_on)),
                text(&line.when),
                line.note.as_deref().map_or(Value::Null, text),
            ]
        })
        .collect();
    records(rows, &["name", "starts", "ends", "planned", "note"])
}

struct PlanLine {
    task: Row,
    days: Option<Window>,
    when: String,
    note: Option<String>,
}

fn planning(who: &Who, tx: &mut dyn Tx, row: &Row, job: &Row) -> Result<Vec<PlanLine>, Fail> {
    let notes = tx.run(PLAN_SQL, &[org(who), text(&plain(row.first()))])?;
    let tasks = tx.run(tasks::LIST, &[org(who), text(&plain(job.first()))])?;
    let work_day = Date::parse(&plain(row.get(DAY)));
    let starts = Date::parse(&plain(job.get(JOB_STARTS)));
    Ok(tasks
        .into_iter()
        .map(|task| {
            let first = starts.and_then(|starts| starts.plus(int(task.get(TASK_OFFSET))));
            let last = first.and_then(|first| first.plus(int(task.get(TASK_DAYS)) - 1));
            let days = first.zip(last).and_then(|(first, last)| Window::new(first, last));
            let when = days.zip(work_day).map_or_else(
                || "Not planned".to_owned(),
                |(days, day)| Planned::against(day, days).to_string(),
            );
            let note = notes
                .iter()
                .find(|planned| planned.first() == task.first())
                .map(|planned| plain(planned.get(1)));
            PlanLine { task, days, when, note }
        })
        .collect())
}

fn set_plan(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    edited(call, tx, plan_set)
}

fn plan_set(who: &Who, tx: &mut dyn Tx, id: &str, body: &str) -> Result<(), Fail> {
    let job_id = editable(who, tx, id)?;
    let mut lines = body.lines();
    let note = lines.next().unwrap_or_default().trim();
    let mut rows = Vec::new();
    for line in lines.map(str::trim).filter(|line| !line.is_empty()) {
        let (task, task_note) = line.split_once('\t').unwrap_or((line, ""));
        let task = task.trim();
        if rows.iter().any(|(planned, _)| *planned == text(task)) {
            return Err(Fail::Invalid(format!("{task} is planned twice")));
        }
        on_job(who, tx, task, &job_id)?;
        rows.push((text(task), text(task_note.trim())));
    }
    tx.run(CLEAR_PLAN, &[org(who), text(id)])?;
    for (task, task_note) in rows {
        tx.run(ADD_PLAN, &[org(who), text(id), task, task_note])?;
    }
    tx.run(PLAN_NOTE, &[org(who), text(id), text(note)])?;
    Ok(())
}

pub(crate) fn printed(who: &Who, tx: &mut dyn Tx, row: &Row, job: &Row) -> Result<Vec<Fields>, Fail> {
    let plan: Vec<Fields> = planning(who, tx, row, job)?
        .into_iter()
        .filter_map(|line| {
            let note = line.note?;
            let notes = if note.is_empty() { "-".to_owned() } else { note };
            Some(vec![
                ("activity", Field::Text(shown(line.task.get(TASK_NAME)))),
                ("planned", Field::Text(line.when)),
                ("notes", Field::Text(notes)),
            ])
        })
        .collect();
    let plan_note = plain(row.get(PLAN_NOTE_AT));
    let noted: Vec<Fields> = if plan_note.is_empty() {
        Vec::new()
    } else {
        vec![vec![("plan_note", Field::Text(plan_note))]]
    };
    let tomorrow: Vec<Fields> = if plan.is_empty() && noted.is_empty() {
        Vec::new()
    } else {
        vec![vec![("plan", Field::List(plan)), ("noted", Field::List(noted))]]
    };
    Ok(tomorrow)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/daily-reports", "daily_reports")
        .operation(&PLAN, Reach::Org)
        .operation(&SET_PLAN, Reach::Org)
}
