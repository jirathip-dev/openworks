use std::collections::BTreeSet;

use openworks_core::{
    Approval, Asked, Call, Declaration, Fail, Id, Mount, Reach, Record, RequestStatus, RequestStep, Right, Row, Tx,
    Value, Who, Word,
};
use openworks_db::manpower::{
    ADD, ADD_DAY, ADD_LINE, CLEAR_DAYS, CLEAR_LINES, DAYS, DISCARD as DISCARD_SQL, GET as GET_SQL, LAST, LINE,
    LINES as LINES_SQL, LINK, LIST as LIST_SQL, MOVE, NAME, SAVE as SAVE_SQL,
};
use openworks_db::{approvals, issues, jobs, workers};

use crate::clients::{changed, org};
use crate::jobs::{date, job};
use crate::projects::{first, plain, records, text};
use crate::tasks::count;

pub(crate) const KIND: Approval = Approval {
    key: "manpower_request",
    needs: Right::Manpower,
    signature: false,
};

/// Lists the manpower requests of the job with the body's id, newest first, as records of kind `manpower_requests`.
pub const LIST: Declaration = openworks_core::list!(
    "list",
    needs: Read,
    record: "manpower_requests",
    queries: [jobs::GET, LIST_SQL],
    list,
);

/// Reads the manpower request with the body's id, as a page of one record of kind `manpower_requests`.
pub const GET: Declaration = openworks_core::list!(
    "get",
    needs: Read,
    record: "manpower_requests",
    queries: [GET_SQL, jobs::GET],
    get,
);

/// Lists the lines of the manpower request with the body's id in order, as records of kind `manpower_request_lines`.
pub const LINES: Declaration = openworks_core::list!(
    "lines",
    needs: Read,
    record: "manpower_request_lines",
    queries: [GET_SQL, jobs::GET, LINES_SQL],
    lines,
);

/// Saves a manpower request from `id` (empty adds a draft), `job_id`, `days` (comma-separated YYYY-MM-DD) and `note` lines, then a line each of tab-separated `id` (empty adds), `title`, `heads`, `hours` (hundredths of an hour) and `worker_id` (empty for anyone); a submitted or declined request is asked for again; answers its id.
pub const SAVE: Declaration = openworks_core::create!(
    "save",
    needs: Write,
    queries: [
        jobs::GET,
        workers::GET,
        GET_SQL,
        LINES_SQL,
        ADD,
        SAVE_SQL,
        CLEAR_DAYS,
        ADD_DAY,
        CLEAR_LINES,
        ADD_LINE,
        approvals::CLOSE,
        approvals::REQUEST,
    ],
    save,
);

/// Submits the draft manpower request with the body's id for approval; answers the approval's id.
pub const SUBMIT: Declaration = openworks_core::write!(
    "submit",
    needs: Write,
    queries: [GET_SQL, jobs::GET, MOVE, approvals::CLOSE, approvals::REQUEST],
    submit,
);

/// Withdraws the submitted manpower request with the body's id, closing its approval; answers its id.
pub const WITHDRAW: Declaration = openworks_core::write!(
    "withdraw",
    needs: Write,
    queries: [GET_SQL, jobs::GET, MOVE, approvals::CLOSE],
    withdraw,
);

/// Adds unnamed lines of one head each to the manpower request from a body of its id, then tab-separated `count`, `title` and `hours` (hundredths of an hour); a submitted or declined request is asked for again; answers the new lines' ids, one a line.
pub const ADD_LINES: Declaration = openworks_core::create!(
    "add-lines",
    needs: Write,
    queries: [GET_SQL, jobs::GET, LAST, ADD_LINE, MOVE, approvals::CLOSE, approvals::REQUEST],
    add_lines,
);

/// Names the worker of a request line of one head from a body of tab-separated `line_id` and `worker_id`, keeping its position and hours; a submitted or declined request is asked for again; answers the line's id.
pub const NAME_LINE: Declaration = openworks_core::write!(
    "name-line",
    needs: Write,
    queries: [
        LINE,
        GET_SQL,
        jobs::GET,
        workers::GET,
        LINES_SQL,
        NAME,
        MOVE,
        approvals::CLOSE,
        approvals::REQUEST,
    ],
    name_line,
);

/// Deletes the draft manpower request with the body's id with its days, lines and issues; answers its id.
pub const DISCARD: Declaration = openworks_core::write!(
    "discard",
    needs: Write,
    queries: [GET_SQL, jobs::GET, issues::CLEAR_REQUEST, CLEAR_LINES, CLEAR_DAYS, DISCARD_SQL],
    discard,
)
.by_hand();

const FIELDS: [&str; 8] = [
    "job_id", "status", "note", "asked_by", "asked_at", "days", "heads", "declined",
];
const LINE_FIELDS: [&str; 5] = ["title", "heads", "hours", "worker_id", "seats"];

const JOB: usize = 1;
const STATUS: usize = 2;
const JOB_PROJECT: usize = 1;
const JOB_STATUS: usize = 3;
const MOST_DAYS: usize = 31;
const MOST_HEADS: i64 = 99;
const MOST_HOURS: i64 = 2400;

struct Line {
    id: String,
    title: String,
    hours: i64,
    asked: Asked,
}

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    job(who, tx, id, Word::Read)?;
    records(tx.run(LIST_SQL, &[org(who), text(id)])?, &FIELDS)
}

fn get(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let row = request(who, tx, body.trim(), Word::Read)?;
    records(vec![row], &FIELDS)
}

fn lines(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    request(who, tx, id, Word::Read)?;
    records(tx.run(LINES_SQL, &[org(who), text(id)])?, &LINE_FIELDS)
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut body = call.body.lines();
    let mut head = || body.next().unwrap_or("").trim();
    let (id, job_id, days, note) = (head(), head(), head(), head());
    let job = open_job(who, tx, job_id)?;
    let days = asked_days(days)?;
    let asked = asked_lines(who, tx, body)?;
    let (id, from) = if id.is_empty() {
        let id = (call.fresh)().0;
        let params = [
            org(who),
            text(&id),
            text(job_id),
            text(note),
            text(&who.person.0),
            Value::Int(call.at),
        ];
        tx.run(ADD, &params)?;
        (id, None)
    } else {
        let row = first(tx.run(GET_SQL, &[org(who), text(id)])?)?;
        if plain(row.get(JOB)) != job_id {
            return Err(Fail::NotFound);
        }
        (id.to_owned(), Some(status(&row)?))
    };
    if let Some(from) = from {
        let to = after(&id, from, RequestStep::Edit)?;
        let params = [
            org(who),
            text(&id),
            text(to.name()),
            text(note),
            text(&who.person.0),
            Value::Int(call.at),
            text(from.name()),
        ];
        changed(tx.run(SAVE_SQL, &params)?)?;
        if to == RequestStatus::Submitted {
            ask(call, tx, &id, &job, note)?;
        }
    }
    put(call, tx, &id, &days, asked)?;
    Ok(id)
}

fn asked_lines<'a>(who: &Who, tx: &mut dyn Tx, body: impl Iterator<Item = &'a str>) -> Result<Vec<Line>, Fail> {
    let asked = body
        .filter(|line| !line.trim().is_empty())
        .map(|line| parse(who, tx, line))
        .collect::<Result<Vec<_>, _>>()?;
    if asked.is_empty() {
        return Err(Fail::Invalid("a request asks for at least one line".to_owned()));
    }
    let mut named = BTreeSet::new();
    if let Some(Asked::Worker(twice)) = asked.iter().map(|line| &line.asked).find(|asked| match asked {
        Asked::Worker(worker) => !named.insert(worker.clone()),
        Asked::Anyone(_) => false,
    }) {
        return Err(Fail::Invalid(format!("worker {} is named twice", twice.0)));
    }
    Ok(asked)
}

fn put(call: &Call, tx: &mut dyn Tx, id: &str, days: &BTreeSet<String>, asked: Vec<Line>) -> Result<(), Fail> {
    let who = call.who;
    let kept: BTreeSet<String> = tx
        .run(LINES_SQL, &[org(who), text(id)])?
        .iter()
        .map(|row| plain(row.first()))
        .collect();
    if let Some(line) = asked
        .iter()
        .find(|line| !line.id.is_empty() && !kept.contains(&line.id))
    {
        return Err(Fail::Invalid(format!("request {id} has no line {}", line.id)));
    }
    tx.run(CLEAR_DAYS, &[org(who), text(id)])?;
    for day in days {
        tx.run(ADD_DAY, &[org(who), text(id), text(day)])?;
    }
    tx.run(CLEAR_LINES, &[org(who), text(id)])?;
    for (sort, line) in (1..).zip(asked) {
        let line_id = if line.id.is_empty() { (call.fresh)().0 } else { line.id };
        let (heads, worker) = match line.asked {
            Asked::Anyone(heads) => (i64::from(heads), Value::Null),
            Asked::Worker(worker) => (1, text(&worker.0)),
        };
        let params = [
            org(who),
            text(&line_id),
            text(id),
            Value::Int(sort),
            text(&line.title),
            Value::Int(heads),
            Value::Int(line.hours),
            worker,
        ];
        tx.run(ADD_LINE, &params)?;
    }
    Ok(())
}

fn submit(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let id = call.body.trim();
    let row = moved(call, tx, id, RequestStep::Submit)?;
    let job = job(call.who, tx, &plain(row.get(JOB)), Word::Write)?;
    ask(call, tx, id, &job, &plain(row.get(3)))
}

fn withdraw(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let id = call.body.trim();
    moved(call, tx, id, RequestStep::Withdraw)?;
    tx.run(approvals::CLOSE, &[org(call.who), text(KIND.key), text(id)])?;
    Ok(id.to_owned())
}

fn discard(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let from = status(&request(who, tx, id, Word::Write)?)?;
    if !from.discards() {
        return Err(Fail::Invalid(format!(
            "request {id} is {} and cannot be discarded",
            from.name()
        )));
    }
    tx.run(issues::CLEAR_REQUEST, &[org(who), text(id)])?;
    tx.run(CLEAR_LINES, &[org(who), text(id)])?;
    tx.run(CLEAR_DAYS, &[org(who), text(id)])?;
    changed(tx.run(DISCARD_SQL, &[org(who), text(id)])?)
}

fn add_lines(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let (id, line) = call.body.split_once('\n').unwrap_or((call.body, ""));
    let id = id.trim();
    let (count, title, hours) = bulk(line)?;
    edited(call, tx, id)?;
    let last = match tx.run(LAST, &[org(who), text(id)])?.first().and_then(|row| row.first()) {
        Some(Value::Int(last)) => *last,
        _ => return Err(Fail::Store("a request's last place is a number".to_owned())),
    };
    let mut added = Vec::new();
    for sort in (last + 1..).take(count) {
        let line_id = (call.fresh)().0;
        let params = [
            org(who),
            text(&line_id),
            text(id),
            Value::Int(sort),
            text(title),
            Value::Int(1),
            Value::Int(hours),
            Value::Null,
        ];
        tx.run(ADD_LINE, &params)?;
        added.push(line_id);
    }
    Ok(added.join("\n"))
}

pub(crate) fn bulk(line: &str) -> Result<(usize, &str, i64), Fail> {
    let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
    let [many, title, hours] = fields[..] else {
        return Err(Fail::Invalid(format!(
            "a bulk add is a count, a position and hours: {line}"
        )));
    };
    let many = count("count", many)?;
    if !(1..=MOST_HEADS).contains(&many) || title.is_empty() {
        return Err(Fail::Invalid(format!(
            "a bulk add is 1 to {MOST_HEADS} of a position: {line}"
        )));
    }
    let hours = count("hours", hours)?;
    if !(1..=MOST_HOURS).contains(&hours) {
        return Err(Fail::Invalid(format!("hours are above 0 and at most 24: {line}")));
    }
    let many = usize::try_from(many).map_err(|_| Fail::Invalid(format!("too many: {line}")))?;
    Ok((many, title, hours))
}

fn name_line(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let fields: Vec<&str> = call.body.split('\t').map(str::trim).collect();
    let [line_id, worker] = fields[..] else {
        return Err(Fail::Invalid("naming a line is its id, then a worker".to_owned()));
    };
    let line = first(tx.run(LINE, &[org(who), text(line_id)])?)?;
    let id = plain(line.get(1));
    if line.get(3) != Some(&Value::Int(1)) {
        return Err(Fail::Invalid(format!("line {line_id} asks for more than one person")));
    }
    active(who, tx, worker)?;
    if tx
        .run(LINES_SQL, &[org(who), text(&id)])?
        .iter()
        .any(|other| plain(other.first()) != line_id && plain(other.get(4)) == worker)
    {
        return Err(Fail::Invalid(format!("worker {worker} is named twice")));
    }
    edited(call, tx, &id)?;
    changed(tx.run(NAME, &[org(who), text(line_id), text(worker)])?)
}

fn edited(call: &Call, tx: &mut dyn Tx, id: &str) -> Result<(), Fail> {
    let row = request(call.who, tx, id, Word::Write)?;
    let job = open_job(call.who, tx, &plain(row.get(JOB)))?;
    let from = status(&row)?;
    let to = after(id, from, RequestStep::Edit)?;
    changed(tx.run(MOVE, &[org(call.who), text(id), text(to.name()), text(from.name())])?)?;
    if to == RequestStatus::Submitted {
        ask(call, tx, id, &job, &plain(row.get(3)))?;
    }
    Ok(())
}

fn active(who: &Who, tx: &mut dyn Tx, worker: &str) -> Result<(), Fail> {
    let row = first(tx.run(workers::GET, &[org(who), text(worker)])?)?;
    if row.get(6) == Some(&Value::Int(0)) {
        return Err(Fail::Invalid(format!("worker {worker} is not active")));
    }
    Ok(())
}

pub(crate) fn decided(call: &Call, tx: &mut dyn Tx, id: &str, yes: bool) -> Result<(), Fail> {
    let who = call.who;
    let row = first(tx.run(GET_SQL, &[org(who), text(id)])?)?;
    let step = if yes {
        RequestStep::Approve
    } else {
        RequestStep::Decline
    };
    let from = status(&row)?;
    let to = after(id, from, step)?;
    changed(tx.run(MOVE, &[org(who), text(id), text(to.name()), text(from.name())])?)?;
    if !yes {
        return Ok(());
    }
    let job_id = plain(row.get(JOB));
    let job = first(tx.run(jobs::GET, &[org(who), text(&job_id), Value::Null])?)?;
    seatable(&job_id, &job)?;
    let days: BTreeSet<String> = tx
        .run(DAYS, &[org(who), text(id)])?
        .iter()
        .map(|row| plain(row.first()))
        .collect();
    for line in tx.run(LINES_SQL, &[org(who), text(id)])? {
        let (line_id, title) = (plain(line.first()), plain(line.get(1)));
        let heads = match line.get(2) {
            Some(Value::Int(heads)) => *heads,
            _ => return Err(Fail::Store("a request line holds its heads".to_owned())),
        };
        let worker = line.get(4).cloned().unwrap_or(Value::Null);
        for _ in 0..heads {
            let seat =
                crate::seats::add(call, tx, &job_id, &title, &worker, Value::Null, &days).map_err(
                    |fail| match fail {
                        Fail::Invalid(why) => Fail::Invalid(format!("line {title}: {why}")),
                        other => other,
                    },
                )?;
            tx.run(LINK, &[org(who), text(&seat), text(&line_id)])?;
        }
    }
    Ok(())
}

fn ask(call: &Call, tx: &mut dyn Tx, id: &str, job: &Row, note: &str) -> Result<String, Fail> {
    let who = call.who;
    tx.run(approvals::CLOSE, &[org(who), text(KIND.key), text(id)])?;
    let params = [
        org(who),
        text(&(call.fresh)().0),
        text(KIND.key),
        text(id),
        text(&who.person.0),
        Value::Int(call.at),
        text(note),
        text(&plain(job.get(JOB_PROJECT))),
    ];
    changed(tx.run(approvals::REQUEST, &params)?)
}

fn moved(call: &Call, tx: &mut dyn Tx, id: &str, step: RequestStep) -> Result<Row, Fail> {
    let row = request(call.who, tx, id, Word::Write)?;
    let from = status(&row)?;
    let to = after(id, from, step)?;
    changed(tx.run(MOVE, &[org(call.who), text(id), text(to.name()), text(from.name())])?)?;
    Ok(row)
}

pub(crate) fn request(who: &Who, tx: &mut dyn Tx, id: &str, word: Word) -> Result<Row, Fail> {
    let row = first(tx.run(GET_SQL, &[org(who), text(id)])?)?;
    job(who, tx, &plain(row.get(JOB)), word)?;
    Ok(row)
}

fn open_job(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Row, Fail> {
    let row = job(who, tx, id, Word::Write)?;
    seatable(id, &row)?;
    Ok(row)
}

fn seatable(id: &str, job: &Row) -> Result<(), Fail> {
    match plain(job.get(JOB_STATUS)).as_str() {
        status @ ("finished" | "cancelled") => Err(Fail::Invalid(format!("job {id} is {status}"))),
        _ => Ok(()),
    }
}

fn asked_days(days: &str) -> Result<BTreeSet<String>, Fail> {
    let days = days
        .split(',')
        .map(str::trim)
        .filter(|day| !day.is_empty())
        .map(|day| date(day).map(|day| day.to_string()))
        .collect::<Result<BTreeSet<_>, _>>()?;
    if days.is_empty() || days.len() > MOST_DAYS {
        return Err(Fail::Invalid(format!("a request asks for 1 to {MOST_DAYS} days")));
    }
    Ok(days)
}

fn parse(who: &Who, tx: &mut dyn Tx, line: &str) -> Result<Line, Fail> {
    let mut fields = line.split('\t').map(str::trim);
    let mut field = || fields.next().unwrap_or("");
    let (id, title, heads, hours, worker) = (field(), field(), field(), field(), field());
    if fields.next().is_some() {
        return Err(Fail::Invalid(format!("a line is 5 tab-separated fields: {line}")));
    }
    if title.is_empty() {
        return Err(Fail::Invalid(format!("a line needs a position: {line}")));
    }
    let heads = count("heads", heads)?;
    if !(1..=MOST_HEADS).contains(&heads) {
        return Err(Fail::Invalid(format!(
            "a line asks for 1 to {MOST_HEADS} heads: {line}"
        )));
    }
    let hours = count("hours", hours)?;
    if !(1..=MOST_HOURS).contains(&hours) {
        return Err(Fail::Invalid(format!(
            "a line's hours are above 0 and at most 24: {line}"
        )));
    }
    let asked = if worker.is_empty() {
        Asked::Anyone(u8::try_from(heads).map_err(|_| Fail::Invalid(format!("too many heads: {line}")))?)
    } else if heads == 1 {
        active(who, tx, worker)?;
        Asked::Worker(Id(worker.to_owned()))
    } else {
        return Err(Fail::Invalid(format!(
            "a line naming a worker asks for one head: {line}"
        )));
    };
    Ok(Line {
        id: id.to_owned(),
        title: title.to_owned(),
        hours,
        asked,
    })
}

fn status(row: &Row) -> Result<RequestStatus, Fail> {
    let name = plain(row.get(STATUS));
    RequestStatus::named(&name).ok_or_else(|| Fail::Store(format!("a request row holds no status but {name}")))
}

fn after(id: &str, from: RequestStatus, step: RequestStep) -> Result<RequestStatus, Fail> {
    from.after(step)
        .ok_or_else(|| Fail::Invalid(format!("request {id} is {} and cannot be {}", from.name(), step.name())))
}

pub(crate) fn mount() -> Mount {
    Mount::new("/manpower", "manpower")
        .operation(&LIST, Reach::Org)
        .operation(&GET, Reach::Org)
        .operation(&LINES, Reach::Org)
        .operation(&SAVE, Reach::Org)
        .operation(&SUBMIT, Reach::Org)
        .operation(&WITHDRAW, Reach::Org)
        .operation(&ADD_LINES, Reach::Org)
        .operation(&NAME_LINE, Reach::Org)
        .operation(&DISCARD, Reach::Org)
}
