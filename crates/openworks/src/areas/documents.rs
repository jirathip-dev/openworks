use openworks_core::{
    Call, Date, Declaration, Expiry, Fail, Id, Mount, Reach, Record, Right, Row, Standing, Tx, Value, Who, Window,
    Word, masked,
};
use openworks_db::document_types::GET as TYPE;
use openworks_db::required_documents::{ADD as REQUIRE_ADD, CLEAR as REQUIRE_CLEAR, LIST as REQUIRED_SQL};
use openworks_db::worker_documents::{
    ADD, CURRENT, EARLIER as EARLIER_SQL, FILE as FILE_SQL, HELD as HELD_SQL, HOLDS, NUMBER as NUMBER_SQL,
};
use openworks_db::{attachments, jobs, orgs, workers};

use crate::clients::{lines, org};
use crate::files::store;
use crate::jobs::{date, job};
use crate::orgs::today;
use crate::projects::{first, plain, records, text};
use crate::router::json;

#[path = "documents/crew.rs"]
mod crew;

/// Reads the document types the job with the body's id requires, a `title<TAB>type` line each; an empty title is every seat.
pub const REQUIRED: Declaration =
    openworks_core::read!("required", needs: Read, queries: [jobs::GET, REQUIRED_SQL], required);

/// Sets every document type a job requires from a body of its id line, then a `title<TAB>type` line each; answers its id.
pub const REQUIRE: Declaration = openworks_core::write!(
    "require",
    right: Right::Plan,
    queries: [jobs::GET, TYPE, REQUIRE_CLEAR, REQUIRE_ADD],
    require,
);

/// Stores a worker's first document of a type from `worker_id`, `type`, `expires_on`, `number`, `issued_on` (each empty for none) and `name` lines, then the content; answers its id.
pub const UPLOAD: Declaration = openworks_core::create!(
    "upload",
    right: Right::Documents,
    queries: [workers::GET, TYPE, HOLDS, attachments::ADD, ADD],
    upload,
)
.by_hand();

/// Stores a new version of the current document with the body's id from `id`, `expires_on`, `number`, `issued_on` (each empty for none) and `name` lines, then the content; answers its id.
pub const REPLACE: Declaration = openworks_core::create!(
    "replace",
    right: Right::Documents,
    queries: [CURRENT, FILE_SQL, attachments::ADD, ADD],
    replace,
)
.by_hand();

/// Reads the current documents of the worker with the body's id with their standing today, and whether the caller may upload and replace.
pub const HELD: Declaration =
    openworks_core::read!("held", needs: Read, queries: [workers::GET, orgs::UTC_OFFSET, HELD_SQL], held);

/// Lists the replaced documents of a worker and type from `worker_id` and `type` lines, newest first, as records of kind `earlier_documents`.
pub const EARLIER: Declaration =
    openworks_core::list!("earlier", needs: Read, record: "earlier_documents", queries: [EARLIER_SQL], earlier);

/// Answers the full number of the document with the body's id, current or earlier; lists show it masked.
pub const NUMBER: Declaration = openworks_core::read!("number", right: Right::Documents, queries: [NUMBER_SQL], number);

/// Answers the file of the document with the body's id, current or earlier, as it was sent.
pub const FILE: Declaration = openworks_core::read!("file", needs: Read, queries: [FILE_SQL], file).by_hand();

const TAG: &str = "documents/";
const NAME: usize = 1;
const FILE_NAME: usize = 2;
const EXPIRES: usize = 4;
const NUMBERED: usize = 8;

fn required(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let id = call.body.trim();
    job(call.who, tx, id, Word::Read)?;
    let rows = tx.run(REQUIRED_SQL, &[org(call.who), text(id)])?;
    Ok(rows
        .iter()
        .map(|row| format!("{}\t{}", plain(row.first()), plain(row.get(1))))
        .collect::<Vec<_>>()
        .join("\n"))
}

fn require(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut body = call.body.lines();
    let id = body.next().unwrap_or("").trim();
    job(who, tx, id, Right::Plan)?;
    tx.run(REQUIRE_CLEAR, &[org(who), text(id)])?;
    let mut kept = Vec::new();
    for line in body.filter(|line| !line.trim().is_empty()) {
        let (title, key) = line.split_once('\t').unwrap_or(("", line));
        let pair = (title.trim(), key.trim());
        if !kept.contains(&pair) {
            first(tx.run(TYPE, &[org(who), text(pair.1)])?)?;
            tx.run(REQUIRE_ADD, &[org(who), text(id), text(pair.0), text(pair.1)])?;
            kept.push(pair);
        }
    }
    Ok(id.to_owned())
}

struct Version<'a> {
    worker: &'a str,
    key: &'a str,
    replaces: Value,
    expires_on: &'a str,
    number: &'a str,
    issued_on: &'a str,
    name: &'a str,
    content: &'a str,
}

fn upload(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [worker, key, expires_on, number, issued_on, name, content] = parts(call.body)?;
    first(tx.run(workers::GET, &[org(who), text(worker)])?)?;
    first(tx.run(TYPE, &[org(who), text(key)])?)?;
    if !tx.run(HOLDS, &[org(who), text(worker), text(key)])?.is_empty() {
        return Err(Fail::Invalid(format!(
            "worker {worker} holds a {key} document already: replace it instead"
        )));
    }
    let replaces = Value::Null;
    add(
        call,
        tx,
        &Version {
            worker,
            key,
            replaces,
            expires_on,
            number,
            issued_on,
            name,
            content,
        },
    )
}

fn replace(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [id, expires_on, number, issued_on, name, content] = parts(call.body)?;
    let Some(old) = tx.run(CURRENT, &[org(who), text(id)])?.into_iter().next() else {
        first(tx.run(FILE_SQL, &[org(who), text(id)])?)?;
        return Err(Fail::Invalid(format!(
            "{id} is not the current document: replace the one that replaced it"
        )));
    };
    let (worker, key) = (plain(old.get(1)), plain(old.get(2)));
    let replaces = text(id);
    add(
        call,
        tx,
        &Version {
            worker: &worker,
            key: &key,
            replaces,
            expires_on,
            number,
            issued_on,
            name,
            content,
        },
    )
}

fn parts<const N: usize>(body: &str) -> Result<[&str; N], Fail> {
    let mut parts = body.splitn(N, '\n');
    let found: [Option<&str>; N] = std::array::from_fn(|at| {
        let part = parts.next();
        if at + 1 == N { part } else { part.map(str::trim) }
    });
    if found.iter().any(Option::is_none) {
        return Err(Fail::Invalid(format!(
            "a document is {} lines, then its content",
            N - 1
        )));
    }
    Ok(found.map(Option::unwrap_or_default))
}

fn day(line: &str) -> Result<Option<Date>, Fail> {
    match line {
        "" => Ok(None),
        day => date(day).map(Some),
    }
}

pub(crate) fn dated(expires_on: &str, issued_on: &str) -> Result<(Option<Date>, Option<Date>), Fail> {
    let (expires_on, issued_on) = (day(expires_on)?, day(issued_on)?);
    if let (Some(issued), Some(expires)) = (issued_on, expires_on)
        && issued > expires
    {
        return Err(Fail::Invalid(format!(
            "a document issued on {issued} cannot expire before it, on {expires}"
        )));
    }
    Ok((expires_on, issued_on))
}

fn add(call: &Call, tx: &mut dyn Tx, version: &Version) -> Result<String, Fail> {
    let (expires_on, issued_on) = dated(version.expires_on, version.issued_on)?;
    let optional = |line: Option<String>| line.map_or(Value::Null, |line| text(&line));
    let tag = format!("{TAG}{}", version.worker);
    let file = store(call, tx, &tag, version.name, version.content.as_bytes())?;
    let id = (call.fresh)().0;
    tx.run(
        ADD,
        &[
            org(call.who),
            text(&id),
            text(version.worker),
            text(version.key),
            text(&file),
            optional(expires_on.map(|day| day.to_string())),
            version.replaces.clone(),
            text(&call.who.person.0),
            Value::Int(call.at),
            optional(Some(version.number.to_owned()).filter(|number| !number.is_empty())),
            optional(issued_on.map(|day| day.to_string())),
        ],
    )?;
    Ok(id)
}

fn may_write(who: &Who) -> String {
    i64::from(who.holds(Right::Documents).is_some()).to_string()
}

fn expiry(row: &Row) -> Result<Expiry, Fail> {
    match row.get(EXPIRES) {
        Some(Value::Text(day)) => date(day).map(Expiry::On),
        _ => Ok(Expiry::Never),
    }
}

fn masking(mut row: Row) -> Row {
    if let Some(Value::Text(number)) = row.get_mut(NUMBERED) {
        *number = masked(number);
    }
    row
}

fn held(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let worker = call.body.trim();
    first(tx.run(workers::GET, &[org(who), text(worker)])?)?;
    let (today, _) = today(call, tx)?;
    let days = Window::new(today, today).ok_or_else(|| Fail::Store("a day is a window".to_owned()))?;
    let mut documents = Vec::new();
    for row in tx.run(HELD_SQL, &[org(who), text(worker)])? {
        let row = masking(row);
        let standing = Standing::of(Some(expiry(&row)?), today, days);
        let mut values = row.into_iter();
        let id = Id(plain(values.next().as_ref()));
        let mut fields = vec![("worker_id", text(worker))];
        fields.extend(
            [
                "type",
                "name",
                "size",
                "expires_on",
                "added_by",
                "added_at",
                "earlier",
                "number",
                "issued_on",
                "link",
            ]
            .into_iter()
            .zip(values),
        );
        fields.insert(2, ("standing", text(standing.name())));
        documents.push(Record { id, fields });
    }
    Ok(json::sections([
        ("may_write", may_write(who)),
        ("documents", json::page(&documents, &[])),
    ]))
}

fn earlier(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let [worker, key] = lines(body)?;
    let rows = tx.run(EARLIER_SQL, &[org(who), text(worker), text(key)])?;
    let rows = rows.into_iter().map(masking).collect();
    let fields = [
        "name",
        "size",
        "expires_on",
        "added_by",
        "added_at",
        "replaced_by",
        "replaced_at",
        "number",
        "issued_on",
        "link",
    ];
    records(rows, &fields)
}

fn number(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let row = first(tx.run(NUMBER_SQL, &[org(call.who), text(call.body.trim())])?)?;
    Ok(plain(row.first()))
}

fn content(call: &Call, tx: &mut dyn Tx, id: &str) -> Result<Vec<u8>, Fail> {
    let row = first(tx.run(FILE_SQL, &[org(call.who), text(id)])?)?;
    let key = format!("{}/{}", call.who.org.0, plain(row.first()));
    call.files.get(&key)?.ok_or(Fail::NotFound)
}

fn file(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let bytes = content(call, tx, call.body.trim())?;
    String::from_utf8(bytes).map_err(|_| Fail::Store("a stored document is not text".to_owned()))
}

pub(crate) fn mount() -> Mount {
    Mount::new("/documents", "documents")
        .operation(&REQUIRED, Reach::Org)
        .operation(&REQUIRE, Reach::Org)
        .operation(&UPLOAD, Reach::Org)
        .operation(&REPLACE, Reach::Org)
        .operation(&HELD, Reach::Org)
        .operation(&EARLIER, Reach::Org)
        .operation(&crew::CREW, Reach::Org)
        .operation(&crew::PDF, Reach::Org)
        .operation(&NUMBER, Reach::Org)
        .operation(&crew::CANDIDATES, Reach::Org)
        .operation(&crew::REQUIREMENTS, Reach::Org)
        .operation(&FILE, Reach::Org)
}
