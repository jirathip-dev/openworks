use openworks_core::{Call, Declaration, Fail, Mount, Reach, Record, Tx, Value, Who, Word};

use crate::manpower::request;
use crate::reports::report;
use openworks_db::issues::{EDIT, GET, OF_REPORT, OF_REQUEST, OPEN, RAISE, TICK};
use openworks_db::{jobs, manpower, reports};

use crate::clients::{changed, org};
use crate::jobs::{job, of_job};
use crate::projects::{first, plain, records, text};

/// Lists the issues of the manpower request with the body's id, oldest first, as records of kind `job_issues`.
pub const OF_REQUEST_LIST: Declaration = openworks_core::list!(
    "of-request",
    needs: Read,
    record: "job_issues",
    queries: [manpower::GET, jobs::GET, OF_REQUEST],
    of_request,
);

/// Lists the issues of the daily report with the body's id, oldest first, as records of kind `job_issues`: those it raised or closed, and the open ones of its job's sent or approved requests for its day.
pub const OF_REPORT_LIST: Declaration = openworks_core::list!(
    "of-report",
    needs: Read,
    record: "job_issues",
    queries: [reports::GET, jobs::GET, OF_REPORT],
    of_report,
);

/// Lists the open issues of the job with the body's id, oldest first, as records of kind `job_issues`.
pub const OPEN_LIST: Declaration =
    openworks_core::list!("open", needs: Read, record: "job_issues", queries: [jobs::GET, OPEN], open);

/// Raises an issue from a body of `request <id>` or `report <id>`, then the issue's one line; answers its id.
pub const RAISE_ISSUE: Declaration = openworks_core::create!(
    "raise",
    needs: Write,
    queries: [manpower::GET, reports::GET, jobs::GET, RAISE],
    raise,
);

/// Changes the issue with the first line's id to the second line; answers its id.
pub const EDIT_ISSUE: Declaration = openworks_core::write!("edit", needs: Write, queries: [GET, jobs::GET, EDIT], edit);

/// Closes an issue from a body of `<id> done [report id]`, on that report when one is named, or opens it again from `<id> open`; answers its id.
pub const TICK_ISSUE: Declaration =
    openworks_core::write!("tick", needs: Write, queries: [GET, reports::GET, jobs::GET, TICK], tick);

const FIELDS: [&str; 9] = [
    "job_id",
    "body",
    "raised_by",
    "raised_at",
    "request_id",
    "report_id",
    "done_by",
    "done_at",
    "done_report_id",
];

const JOB: usize = 1;
const REPORT_DAY: usize = 2;

fn of_request(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    request(who, tx, id, Word::Read)?;
    records(tx.run(OF_REQUEST, &[org(who), text(id)])?, &FIELDS)
}

fn of_report(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    let row = report(who, tx, id, Word::Read)?;
    let params = [
        org(who),
        text(id),
        text(&plain(row.get(JOB))),
        text(&plain(row.get(REPORT_DAY))),
    ];
    records(tx.run(OF_REPORT, &params)?, &FIELDS)
}

fn open(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    of_job(who, tx, body, OPEN, &FIELDS)
}

fn raise(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let (head, said) = call.body.split_once('\n').unwrap_or((call.body, ""));
    let said = one_line(said)?;
    let (job_id, request_id, report_id) = match head.split_whitespace().collect::<Vec<_>>()[..] {
        ["request", id] => (
            plain(request(who, tx, id, Word::Write)?.get(JOB)),
            text(id),
            Value::Null,
        ),
        ["report", id] => (plain(report(who, tx, id, Word::Write)?.get(JOB)), Value::Null, text(id)),
        _ => {
            return Err(Fail::Invalid(
                "an issue is raised on `request <id>` or `report <id>`".to_owned(),
            ));
        }
    };
    let id = (call.fresh)().0;
    let params = [
        org(who),
        text(&id),
        text(&job_id),
        text(said),
        text(&who.person.0),
        Value::Int(call.at),
        request_id,
        report_id,
    ];
    tx.run(RAISE, &params)?;
    Ok(id)
}

fn edit(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let (id, said) = call.body.split_once('\n').unwrap_or((call.body, ""));
    let id = id.trim();
    issue(call.who, tx, id)?;
    changed(tx.run(EDIT, &[org(call.who), text(id), text(one_line(said)?)])?)
}

fn tick(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let (id, done, on) = match call.body.split_whitespace().collect::<Vec<_>>()[..] {
        [id, "done"] => (id, true, None),
        [id, "done", on] => (id, true, Some(on)),
        [id, "open"] => (id, false, None),
        _ => return Err(Fail::Invalid("a tick is an id, then done or open".to_owned())),
    };
    let job_id = issue(who, tx, id)?;
    let on = match on {
        Some(on) if plain(report(who, tx, on, Word::Write)?.get(JOB)) != job_id => {
            return Err(Fail::Invalid(format!("report {on} is not on the issue's job")));
        }
        Some(on) => text(on),
        None => Value::Null,
    };
    let params = if done {
        [org(who), text(id), text(&who.person.0), Value::Int(call.at), on]
    } else {
        [org(who), text(id), Value::Null, Value::Null, Value::Null]
    };
    changed(tx.run(TICK, &params)?)
}

fn one_line(said: &str) -> Result<&str, Fail> {
    let said = said.trim();
    if said.is_empty() || said.contains(char::is_control) {
        return Err(Fail::Invalid("an issue is one line".to_owned()));
    }
    Ok(said)
}

fn issue(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<String, Fail> {
    let job_id = plain(first(tx.run(GET, &[org(who), text(id)])?)?.get(JOB));
    job(who, tx, &job_id, Word::Write)?;
    Ok(job_id)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/issues", "job_issues")
        .operation(&OF_REQUEST_LIST, Reach::Org)
        .operation(&OF_REPORT_LIST, Reach::Org)
        .operation(&OPEN_LIST, Reach::Org)
        .operation(&RAISE_ISSUE, Reach::Org)
        .operation(&EDIT_ISSUE, Reach::Org)
        .operation(&TICK_ISSUE, Reach::Org)
}
