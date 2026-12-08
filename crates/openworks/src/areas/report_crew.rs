use std::collections::BTreeSet;

use openworks_core::{Call, Declaration, Fail, Mount, Reach, Record, Tx, Value, Who, Word};
use openworks_db::crew::{ADD, GET, LAST, LIST, PLANNED, REMOVE, SET};
use openworks_db::{jobs, reports, workers};

use crate::clients::{changed, org};
use crate::manpower::bulk;
use crate::projects::{first, plain, records, text};
use crate::reports::{editable, report};
use crate::tasks::count;

/// Lists the crew of the report with the body's id in order, as records of kind `report_crew`: position, planned hours (from its approved request line, null for anyone added), worked hours (hundredths of an hour), worker, whether present and the request line.
pub const CREW: Declaration = openworks_core::list!(
    "crew",
    needs: Read,
    record: "report_crew",
    queries: [reports::GET, jobs::GET, LIST],
    crew,
);

/// Lists the lines of the approved manpower requests of the report with the body's id, for its job and day, as records of kind `manpower_request_lines`.
pub const PLAN_LINES: Declaration = openworks_core::list!(
    "planned",
    needs: Read,
    record: "manpower_request_lines",
    queries: [reports::GET, jobs::GET, PLANNED],
    planned,
);

/// Fills the crew of the report with the body's id from its job's approved requests for its day, a present row a head with the line's hours, unless it has crew; answers the rows' ids, one a line.
pub const FILL: Declaration = openworks_core::create!(
    "crew-fill",
    needs: Write,
    queries: [reports::GET, jobs::GET, LIST, PLANNED, ADD],
    fill,
);

/// Adds unnamed present rows to a report's crew from a body of its id, then tab-separated `count`, `position` and `hours` (hundredths of an hour); answers the rows' ids, one a line.
pub const ADD_ROWS: Declaration = openworks_core::create!(
    "crew-add",
    needs: Write,
    queries: [reports::GET, jobs::GET, LAST, ADD],
    add,
);

/// Sets a crew row from tab-separated `row_id`, `worker_id` (empty for none), `present` or `absent` and worked `hours` (hundredths of an hour, 0 when absent), keeping its position and planned hours; answers its id.
pub const SET_ROW: Declaration = openworks_core::write!(
    "crew-set",
    needs: Write,
    queries: [GET, reports::GET, jobs::GET, workers::GET, LIST, SET],
    set,
);

/// Removes the crew row with the body's id; answers its id.
pub const REMOVE_ROW: Declaration = openworks_core::write!(
    "crew-remove",
    needs: Write,
    queries: [GET, reports::GET, jobs::GET, REMOVE],
    remove,
);

const JOB: usize = 1;
const DAY: usize = 2;
const MOST_HOURS: i64 = 2400;

fn crew(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    report(who, tx, id, Word::Read)?;
    records(
        tx.run(LIST, &[org(who), text(id)])?,
        &["position", "planned", "worked", "worker_id", "present", "line_id"],
    )
}

fn planned(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let row = report(who, tx, body.trim(), Word::Read)?;
    let params = [org(who), text(&plain(row.get(JOB))), text(&plain(row.get(DAY)))];
    records(tx.run(PLANNED, &params)?, &["title", "heads", "hours", "worker_id"])
}

fn fill(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let row = report(who, tx, id, Word::Write)?;
    if !tx.run(LIST, &[org(who), text(id)])?.is_empty() {
        return Err(Fail::Invalid(format!("report {id} has its crew already")));
    }
    let params = [org(who), text(&plain(row.get(JOB))), text(&plain(row.get(DAY)))];
    let mut named = BTreeSet::new();
    let mut added = Vec::new();
    for line in tx.run(PLANNED, &params)? {
        let heads = match line.get(2) {
            Some(Value::Int(heads)) => *heads,
            _ => return Err(Fail::Store("a request line holds its heads".to_owned())),
        };
        let worker = match line.get(4) {
            Some(Value::Text(worker)) if named.insert(worker.clone()) => text(worker),
            _ => Value::Null,
        };
        for head in 0..heads {
            let worker = if head == 0 { worker.clone() } else { Value::Null };
            let row = (
                line.get(1).cloned().unwrap_or(Value::Null),
                line.get(3).cloned().unwrap_or(Value::Null),
                worker,
                line.first().cloned().unwrap_or(Value::Null),
            );
            added.push(put(call, tx, id, added.len() + 1, row)?);
        }
    }
    if added.is_empty() {
        return Err(Fail::Invalid(format!("no approved request plans report {id}'s day")));
    }
    Ok(added.join("\n"))
}

fn add(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let (id, line) = call.body.split_once('\n').unwrap_or((call.body, ""));
    let id = id.trim();
    let (many, position, hours) = bulk(line)?;
    editable(who, tx, id)?;
    let last = match tx.run(LAST, &[org(who), text(id)])?.first().and_then(|row| row.first()) {
        Some(Value::Int(last)) => usize::try_from(*last).unwrap_or(0),
        _ => return Err(Fail::Store("a report's last crew place is a number".to_owned())),
    };
    (last + 1..=last + many)
        .map(|sort| {
            put(
                call,
                tx,
                id,
                sort,
                (text(position), Value::Int(hours), Value::Null, Value::Null),
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|added| added.join("\n"))
}

fn put(call: &Call, tx: &mut dyn Tx, id: &str, sort: usize, row: (Value, Value, Value, Value)) -> Result<String, Fail> {
    let (position, hours, worker, line) = row;
    let row_id = (call.fresh)().0;
    let sort = i64::try_from(sort).map_err(|_| Fail::Invalid("too many crew rows".to_owned()))?;
    let params = [
        org(call.who),
        text(&row_id),
        text(id),
        Value::Int(sort),
        position,
        hours,
        Value::Int(1),
        worker,
        line,
    ];
    tx.run(ADD, &params)?;
    Ok(row_id)
}

fn set(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let fields: Vec<&str> = call.body.split('\t').map(str::trim).collect();
    let [row_id, worker, site, hours] = fields[..] else {
        return Err(Fail::Invalid(
            "a crew row is its id, a worker or none, present or absent, and hours".to_owned(),
        ));
    };
    let id = plain(first(tx.run(GET, &[org(who), text(row_id)])?)?.get(1));
    editable(who, tx, &id)?;
    let hours = count("hours", hours)?;
    let present = match site {
        "present" if hours <= MOST_HOURS => 1,
        "absent" if hours == 0 => 0,
        "present" => return Err(Fail::Invalid(format!("hours are at most 24, not {hours}"))),
        "absent" => return Err(Fail::Invalid("someone absent worked no hours".to_owned())),
        _ => return Err(Fail::Invalid(format!("on site is present or absent, not {site}"))),
    };
    let worker = if worker.is_empty() {
        Value::Null
    } else {
        first(tx.run(workers::GET, &[org(who), text(worker)])?)?;
        if tx
            .run(LIST, &[org(who), text(&id)])?
            .iter()
            .any(|other| plain(other.first()) != row_id && plain(other.get(4)) == worker)
        {
            return Err(Fail::Invalid(format!("worker {worker} is on this report twice")));
        }
        text(worker)
    };
    let params = [org(who), text(row_id), worker, Value::Int(present), Value::Int(hours)];
    changed(tx.run(SET, &params)?)
}

fn remove(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let row_id = call.body.trim();
    let id = plain(first(tx.run(GET, &[org(who), text(row_id)])?)?.get(1));
    editable(who, tx, &id)?;
    changed(tx.run(REMOVE, &[org(who), text(row_id)])?)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/daily-reports", "daily_reports")
        .operation(&CREW, Reach::Org)
        .operation(&PLAN_LINES, Reach::Org)
        .operation(&FILL, Reach::Org)
        .operation(&ADD_ROWS, Reach::Org)
        .operation(&SET_ROW, Reach::Org)
        .operation(&REMOVE_ROW, Reach::Org)
}
