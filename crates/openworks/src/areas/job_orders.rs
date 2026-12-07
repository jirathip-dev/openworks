use std::fmt::Write as _;

use openworks_core::{Call, Declaration, Fail, Mount, Needs, Reach, Record, Right, Row, Tx, Value, Who, Word};
use openworks_db::job_orders::{
    ADD, ADD_LINE, CLEAR, DRAFT, GET as GET_SQL, ISSUE as ISSUE_SQL, LINES, LIST as LIST_SQL, RECEIVE as RECEIVE_SQL,
    SUPERSEDE,
};
use openworks_db::{clients, jobs, members, orgs, projects, sites};

use crate::clients::{changed, org};
use crate::jobs::job;
use crate::projects::{first, plain, project, record, text};
use crate::router::print::{moment, shown};

/// Lists the revisions of the job with the body's id, oldest first, as records of kind `job_orders`.
pub const LIST: Declaration = openworks_core::list!(
    "list",
    needs: Read,
    record: "job_orders",
    queries: [jobs::GET, LIST_SQL, LINES],
    list,
);

/// Reads the revision with the body's id, as a page of one record of kind `job_orders`.
pub const GET: Declaration = openworks_core::list!(
    "get",
    needs: Read,
    record: "job_orders",
    queries: [GET_SQL, jobs::GET, LINES],
    get,
);

/// Prints the revision with the body's id as plain text: its job, revision, status, receipt and numbered lines.
pub const PRINT: Declaration = openworks_core::read!("print", needs: Read, queries: [GET_SQL, jobs::GET, LINES], print);

/// Prints the issued revision with the body's id as a PDF under the org's current letterhead: its job's number, client, site and dates, numbered lines, issuer and receiver; answers it as a `data:application/pdf;base64,` URL.
pub const PDF: Declaration = openworks_core::read!(
    "pdf",
    needs: Read,
    queries: [GET_SQL, jobs::GET, projects::GET, clients::GET, sites::GET, LINES, members::NAME, orgs::LETTERHEAD],
    pdf,
);

/// Saves a job's draft revision from a body of the job's id, then one line each; with no draft it starts the next revision.
pub const SAVE: Declaration = openworks_core::write!(
    "save",
    right: Right::Plan,
    queries: [jobs::GET, DRAFT, ADD, CLEAR, ADD_LINE],
    save,
);

/// Issues the draft revision with the body's id once its job has a number, client, site and dates and it has a line, superseding the job's last issued one.
pub const ISSUE: Declaration = openworks_core::write!(
    "issue",
    right: Right::Plan,
    queries: [GET_SQL, jobs::GET, projects::GET, LINES, SUPERSEDE, ISSUE_SQL],
    issue,
);

/// Marks the issued revision with the body's id received by the caller, a member of its job's project.
pub const RECEIVE: Declaration =
    openworks_core::write!("receive", needs: Write, queries: [GET_SQL, jobs::GET, RECEIVE_SQL], receive);

const TEMPLATE: &str = include_str!("../../templates/job_order.typ");

const FIELDS: [&str; 8] = [
    "job_id",
    "revision",
    "status",
    "issued_by",
    "issued_at",
    "received_by",
    "received_at",
    "lines",
];

const JOB: usize = 1;
const REVISION: usize = 2;
const STATUS: usize = 3;
const ISSUED_BY: usize = 4;
const ISSUED_AT: usize = 5;
const RECEIVED_BY: usize = 6;
const RECEIVED_AT: usize = 7;
const PROJECT: usize = 1;
const NUMBER: usize = 2;
const PLANNED_START: usize = 7;
const PLANNED_END: usize = 8;
const NAMED: usize = 1;
const SITE_NAME: usize = 2;
const CLIENT: usize = 2;
const SITE: usize = 3;

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    job(who, tx, id, Word::Read)?;
    let rows = tx.run(LIST_SQL, &[org(who), text(id)])?;
    rows.into_iter().map(|row| with_lines(who, tx, row)).collect()
}

fn get(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let (row, _) = order(who, tx, body.trim(), Word::Read)?;
    Ok(vec![with_lines(who, tx, row)?])
}

fn print(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let (row, job) = order(who, tx, call.body.trim(), Word::Read)?;
    let number = match job.get(NUMBER) {
        Some(Value::Text(number)) => number.clone(),
        _ => plain(job.first()),
    };
    let revision = match row.get(REVISION) {
        Some(Value::Int(revision)) => *revision,
        _ => return Err(Fail::Store("a job order row holds no revision".to_owned())),
    };
    let status = match (plain(row.get(STATUS)).as_str(), row.get(RECEIVED_BY)) {
        ("draft", _) => "draft".to_owned(),
        (status, Some(Value::Text(lead))) => {
            format!("{status}, issued by {}, received by {lead}", plain(row.get(ISSUED_BY)))
        }
        (status, _) => format!("{status}, issued by {}, not yet received", plain(row.get(ISSUED_BY))),
    };
    let mut print = format!("Job order {number}, revision {revision}\n{status}\n");
    for (at, line) in (1..).zip(lines(who, tx, &row)?) {
        writeln!(print, "{at}. {line}").map_err(|_| Fail::Store("the print did not write".to_owned()))?;
    }
    Ok(print)
}

fn pdf(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let (row, job) = order(who, tx, id, Word::Read)?;
    if plain(row.get(STATUS)) == "draft" {
        return Err(Fail::Invalid(format!("{id} is a draft, not an issued revision")));
    }
    let place = project(who, tx, &plain(job.get(PROJECT)), Word::Read)?;
    let client = named(tx, clients::GET, who, place.get(CLIENT), NAMED)?;
    let site = named(tx, sites::GET, who, place.get(SITE), SITE_NAME)?;
    let data = serde_json::json!({
        "number": shown(job.get(NUMBER)),
        "revision": shown(row.get(REVISION)),
        "client": client,
        "site": site,
        "starts": shown(job.get(PLANNED_START)),
        "ends": shown(job.get(PLANNED_END)),
        "lines": lines(who, tx, &row)?,
        "issued_by": person(who, tx, row.get(ISSUED_BY))?,
        "issued_at": time(row.get(ISSUED_AT)),
        "received_by": person(who, tx, row.get(RECEIVED_BY))?,
        "received_at": time(row.get(RECEIVED_AT)),
    });
    let printed = crate::orgs::pdf(call, tx, TEMPLATE, &data, &[])?;
    Ok(format!("data:application/pdf;base64,{}", base64(&printed)))
}

pub(crate) fn named(
    tx: &mut dyn Tx,
    sql: &'static str,
    who: &Who,
    id: Option<&Value>,
    at: usize,
) -> Result<String, Fail> {
    match id {
        Some(Value::Text(id)) => Ok(shown(first(tx.run(sql, &[org(who), text(id)])?)?.get(at))),
        _ => Ok(String::new()),
    }
}

pub(crate) fn person(who: &Who, tx: &mut dyn Tx, id: Option<&Value>) -> Result<String, Fail> {
    let Some(Value::Text(id)) = id else {
        return Ok(String::new());
    };
    let found = tx.run(members::NAME, &[org(who), text(id)])?;
    Ok(match found.into_iter().flatten().next() {
        Some(Value::Text(name)) => name,
        _ => id.clone(),
    })
}

fn time(at: Option<&Value>) -> String {
    match at {
        Some(Value::Int(at)) => moment(*at),
        _ => String::new(),
    }
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let [a, b, c] = std::array::from_fn(|at| chunk.get(at).copied().unwrap_or(0));
        let joined = u32::from_be_bytes([0, a, b, c]);
        for at in 0..4 {
            let sextet = usize::try_from(joined >> (18 - 6 * at) & 63).unwrap_or(0);
            let digit = ALPHABET.get(sextet).filter(|_| at <= chunk.len());
            encoded.push(digit.map_or('=', |&byte| char::from(byte)));
        }
    }
    encoded
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let (id, body) = call.body.split_once('\n').unwrap_or((call.body, ""));
    let id = id.trim();
    let steps: Vec<&str> = body.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    if steps.is_empty() {
        return Err(Fail::Invalid("a job order needs a line".to_owned()));
    }
    job(who, tx, id, Right::Plan)?;
    let order = if let Ok(draft) = changed(tx.run(DRAFT, &[org(who), text(id)])?) {
        draft
    } else {
        let order = (call.fresh)().0;
        tx.run(ADD, &[org(who), text(&order), text(id)])?;
        order
    };
    tx.run(CLEAR, &[org(who), text(&order)])?;
    for (at, step) in (1..).zip(steps) {
        tx.run(ADD_LINE, &[org(who), text(&order), Value::Int(at), text(step)])?;
    }
    Ok(order)
}

fn issue(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let (row, job) = order(who, tx, id, Right::Plan)?;
    if plain(row.get(STATUS)) != "draft" {
        return Err(Fail::Invalid(format!("{id} is issued and does not change")));
    }
    let place = project(who, tx, &plain(job.get(PROJECT)), Right::Plan)?;
    let missing: Vec<&str> = [
        ("number", job.get(NUMBER)),
        ("client", place.get(CLIENT)),
        ("site", place.get(SITE)),
        ("dates", job.get(PLANNED_START)),
    ]
    .into_iter()
    .filter(|(_, value)| matches!(value, None | Some(Value::Null)))
    .map(|(name, _)| name)
    .chain(lines(who, tx, &row)?.is_empty().then_some("lines"))
    .collect();
    if !missing.is_empty() {
        return Err(Fail::Invalid(format!("{id} needs {}", missing.join(", "))));
    }
    tx.run(SUPERSEDE, &[org(who), text(&plain(row.get(JOB)))])?;
    changed(tx.run(
        ISSUE_SQL,
        &[org(who), text(id), text(&who.person.0), Value::Int(call.at)],
    )?)
}

fn receive(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    order(who, tx, id, Word::Write)?;
    let received = tx.run(
        RECEIVE_SQL,
        &[org(who), text(id), text(&who.person.0), Value::Int(call.at)],
    )?;
    changed(received).map_err(|_| Fail::Invalid(format!("{id} is not the issued revision")))
}

fn order(who: &Who, tx: &mut dyn Tx, id: &str, needs: impl Into<Needs>) -> Result<(Row, Row), Fail> {
    let row = first(tx.run(GET_SQL, &[org(who), text(id)])?)?;
    let job = job(who, tx, &plain(row.get(JOB)), needs)?;
    Ok((row, job))
}

fn lines(who: &Who, tx: &mut dyn Tx, row: &Row) -> Result<Vec<String>, Fail> {
    let rows = tx.run(LINES, &[org(who), text(&plain(row.first()))])?;
    Ok(rows.iter().map(|line| plain(line.first())).collect())
}

fn with_lines(who: &Who, tx: &mut dyn Tx, mut row: Row) -> Result<Record, Fail> {
    let lines = lines(who, tx, &row)?.join("\n");
    row.push(text(&lines));
    record(row, &FIELDS)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/job-orders", "job_orders")
        .operation(&LIST, Reach::Org)
        .operation(&GET, Reach::Org)
        .operation(&PRINT, Reach::Org)
        .operation(&PDF, Reach::Org)
        .operation(&SAVE, Reach::Org)
        .operation(&ISSUE, Reach::Org)
        .operation(&RECEIVE, Reach::Org)
}
