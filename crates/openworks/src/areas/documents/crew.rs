use std::collections::BTreeMap;

use openworks_core::{Call, Chip, Date, Declaration, Fail, Id, Record, Row, Standing, Tx, Value, Who, Window, Word};
use openworks_db::document_types::GET as TYPE;
use openworks_db::required_documents::LIST as REQUIRED_SQL;
use openworks_db::worker_documents::{FILE as FILE_SQL, HELD as HELD_SQL};
use openworks_db::{clients, jobs, members, orgs, projects, seats, sites, workers};

use super::{EXPIRES, FILE_NAME, NAME, NUMBERED, content, expiry, masking, may_write};
use crate::UtcOffset;
use crate::clients::{lines, org};
use crate::job_orders::{base64, named, person};
use crate::jobs::{date, job, window};
use crate::orgs::today;
use crate::projects::{first, plain, project, reaching, text};
use crate::router::json;
use crate::router::print::{moment, shown};

/// Reads each seated person's chip on the job with the body's id and the standing of each type their seat needs, judged on the job's days.
pub const CREW: Declaration = openworks_core::read!(
    "crew",
    needs: Read,
    queries: [jobs::GET, orgs::UTC_OFFSET, REQUIRED_SQL, seats::LIST, HELD_SQL],
    crew,
);

/// Prints the crew documents of the job with the body's id as one PDF under the letterhead: a cover, then each seated person's divider and the current file of each document their seat needs; answers it as a `data:application/pdf;base64,` URL.
pub const PDF: Declaration = openworks_core::read!(
    "pdf",
    needs: Read,
    queries: [
        jobs::GET,
        orgs::UTC_OFFSET,
        REQUIRED_SQL,
        seats::LIST,
        HELD_SQL,
        projects::GET,
        workers::GET,
        TYPE,
        FILE_SQL,
        clients::GET,
        sites::GET,
        members::NAME,
        orgs::LETTERHEAD
    ],
    pdf,
);
/// Reads who could fill the seat with the body's id: each active worker not seated on its job, with the chip the seat would show and the standing of each type it needs, judged on the job's days, and any other job of theirs on those days.
pub const CANDIDATES: Declaration = openworks_core::read!(
    "candidates",
    needs: Read,
    queries: [seats::GET, jobs::GET, orgs::UTC_OFFSET, REQUIRED_SQL, seats::LIST, workers::LIST, HELD_SQL, seats::ELSEWHERE],
    candidates,
);

/// Reads, for each job planned from the body's `from` day to its `to` day, how many of its seats are filled, not valid and expire during the job.
pub const REQUIREMENTS: Declaration = openworks_core::read!(
    "requirements",
    needs: Read,
    queries: [jobs::BOARD, orgs::UTC_OFFSET, REQUIRED_SQL, seats::LIST, HELD_SQL],
    requirements,
);

const PROJECT: usize = 1;
const JOB_NUMBER: usize = 2;
const CLIENT: usize = 2;
const SITE: usize = 3;
const SITE_NAME: usize = 2;
const TEMPLATE: &str = include_str!("../../../templates/crew_documents.typ");

fn job_days(row: &Row, today: Date) -> Result<Window, Fail> {
    let day = |at: usize| match row.get(at) {
        Some(Value::Text(day)) => date(day).map(Some),
        _ => Ok(None),
    };
    let starts_on = day(7)?.unwrap_or(today);
    let ends_on = day(8)?.unwrap_or(starts_on);
    Window::new(starts_on, ends_on).ok_or_else(|| Fail::Store("a job ends before it starts".to_owned()))
}

type Holding = BTreeMap<String, Vec<Row>>;

fn holding<'a>(who: &Who, tx: &mut dyn Tx, cache: &'a mut Holding, worker: &str) -> Result<&'a [Row], Fail> {
    if !cache.contains_key(worker) {
        let rows = tx.run(HELD_SQL, &[org(who), text(worker)])?;
        cache.insert(worker.to_owned(), rows.into_iter().map(masking).collect());
    }
    Ok(cache.get(worker).map_or(&[][..], Vec::as_slice))
}

struct Judged {
    key: String,
    standing: Standing,
    document: Option<Row>,
}

fn judge(needed: &[Row], title: &str, held: &[Row], today: Date, days: Window) -> Result<Vec<Judged>, Fail> {
    types_of(needed, title)
        .into_iter()
        .map(|key| {
            let document = held.iter().find(|row| plain(row.get(1)) == key).cloned();
            let standing = Standing::of(document.as_ref().map(expiry).transpose()?, today, days);
            Ok(Judged {
                key,
                standing,
                document,
            })
        })
        .collect()
}

fn chip(judged: &[Judged]) -> Chip {
    Chip::of(judged.iter().map(|need| need.standing))
}

struct Seated {
    seat: String,
    title: String,
    worker: String,
    needs: Vec<Judged>,
}

struct Crew {
    job: Row,
    days: Window,
    offset: UtcOffset,
    seats: Vec<Seated>,
}

fn seated(call: &Call, tx: &mut dyn Tx) -> Result<Crew, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let job = job(who, tx, id, Word::Read)?;
    let (today, offset) = today(call, tx)?;
    let days = job_days(&job, today)?;
    let needed = tx.run(REQUIRED_SQL, &[org(who), text(id)])?;
    let mut seats = Vec::new();
    let mut cache = Holding::new();
    for seat in tx.run(seats::LIST, &[org(who), text(id)])? {
        let (seat_id, title) = (plain(seat.first()), plain(seat.get(2)));
        let Some(Value::Text(worker)) = seat.get(3) else {
            continue;
        };
        let needs = judge(&needed, &title, holding(who, tx, &mut cache, worker)?, today, days)?;
        seats.push(Seated {
            seat: seat_id,
            title,
            worker: worker.clone(),
            needs,
        });
    }
    Ok(Crew {
        job,
        days,
        offset,
        seats,
    })
}

fn crew(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let crew = seated(call, tx)?;
    let mut chips = Vec::new();
    let mut required = Vec::new();
    for seat in &crew.seats {
        required.extend(seat.needs.iter().map(|need| self::need(&seat.seat, "seat_id", need)));
        let fields = vec![
            ("worker_id", text(&seat.worker)),
            ("title", text(&seat.title)),
            ("chip", text(chip(&seat.needs).name())),
        ];
        chips.push(Record {
            id: Id(seat.seat.clone()),
            fields,
        });
    }
    Ok(json::sections([
        ("may_write", may_write(call.who)),
        ("starts_on", json::text(&crew.days.starts_on().to_string())),
        ("ends_on", json::text(&crew.days.ends_on().to_string())),
        ("utc_offset", json::text(&crew.offset.to_string())),
        ("seats", json::page(&chips, &[])),
        ("required", json::page(&required, &[])),
    ]))
}

fn pdf(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let crew = seated(call, tx)?;
    let place = project(who, tx, &plain(crew.job.get(PROJECT)), Word::Read)?;
    let mut files = Vec::new();
    let mut people = Vec::new();
    for seat in &crew.seats {
        let worker = first(tx.run(workers::GET, &[org(who), text(&seat.worker)])?)?;
        let mut documents = Vec::new();
        for need in &seat.needs {
            let document = &need.document;
            let kind = first(tx.run(TYPE, &[org(who), text(&need.key)])?)?;
            let at = match document {
                Some(row) if row.get(FILE_NAME).is_some_and(|name| *name != Value::Null) => {
                    files.push((plain(row.get(FILE_NAME)), content(call, tx, &plain(row.first()))?));
                    Some(files.len() - 1)
                }
                _ => None,
            };
            let expires = document
                .as_ref()
                .and_then(|row| row.get(EXPIRES))
                .map(|on| plain(Some(on)));
            documents.push(serde_json::json!({
                "type": shown(kind.get(NAME)),
                "standing": need.standing.name(),
                "file": document.as_ref().map(|row| plain(row.get(FILE_NAME))),
                "expires": expires.filter(|on| !on.is_empty()),
                "link": document.as_ref().map(|row| plain(row.get(NUMBERED + 2))).filter(|link| !link.is_empty()),
                "at": at,
            }));
        }
        people.push(serde_json::json!({
            "name": shown(worker.get(NAME)),
            "seat": seat.title,
            "chip": chip(&seat.needs).name(),
            "documents": documents,
        }));
    }
    let data = serde_json::json!({
        "number": shown(crew.job.get(JOB_NUMBER)),
        "project": shown(place.get(NAME)),
        "client": named(tx, clients::GET, who, place.get(CLIENT), NAME)?,
        "site": named(tx, sites::GET, who, place.get(SITE), SITE_NAME)?,
        "starts": crew.days.starts_on().to_string(),
        "ends": crew.days.ends_on().to_string(),
        "made": moment(call.at),
        "made_by": person(who, tx, Some(&text(&who.person.0)))?,
        "people": people,
    });
    let printed = crate::orgs::pdf(call, tx, TEMPLATE, &data, &files)?;
    Ok(format!("data:application/pdf;base64,{}", base64(&printed)))
}

fn candidates(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let seat = first(tx.run(seats::GET, &[org(who), text(call.body.trim())])?)?;
    let (job_id, title) = (plain(seat.get(1)), plain(seat.get(2)));
    let row = job(who, tx, &job_id, Word::Read)?;
    let (today, _) = today(call, tx)?;
    let days = job_days(&row, today)?;
    let needed = tx.run(REQUIRED_SQL, &[org(who), text(&job_id)])?;
    let seated: Vec<Value> = tx
        .run(seats::LIST, &[org(who), text(&job_id)])?
        .into_iter()
        .filter_map(|seat| seat.into_iter().nth(3))
        .collect();
    let elsewhere = tx.run(
        seats::ELSEWHERE,
        &[
            org(who),
            text(&job_id),
            text(&days.starts_on().to_string()),
            text(&days.ends_on().to_string()),
            reaching(who, Word::Read)?,
        ],
    )?;
    let mut people = Vec::new();
    let mut required = Vec::new();
    let mut cache = Holding::new();
    for worker in tx.run(workers::LIST, &[org(who)])? {
        let id = plain(worker.first());
        if worker.get(6) == Some(&Value::Int(0)) || seated.contains(&text(&id)) {
            continue;
        }
        let judged = judge(&needed, &title, holding(who, tx, &mut cache, &id)?, today, days)?;
        required.extend(judged.iter().map(|need| self::need(&id, "worker_id", need)));
        let booked = elsewhere.iter().find(|row| plain(row.first()) == id);
        let column = |at: usize| booked.and_then(|row| row.get(at)).cloned().unwrap_or(Value::Null);
        let fields = vec![
            ("name", worker.get(1).cloned().unwrap_or(Value::Null)),
            ("team_id", worker.get(3).cloned().unwrap_or(Value::Null)),
            ("chip", text(chip(&judged).name())),
            ("booked_job_id", column(1)),
            ("booked_from", column(2)),
            ("booked_to", column(3)),
        ];
        people.push(Record { id: Id(id), fields });
    }
    Ok(json::sections([
        ("seat_id", json::text(&plain(seat.first()))),
        ("title", json::text(&title)),
        ("starts_on", json::text(&days.starts_on().to_string())),
        ("ends_on", json::text(&days.ends_on().to_string())),
        ("candidates", json::page(&people, &[])),
        ("required", json::page(&required, &[])),
    ]))
}

fn requirements(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [from, to] = lines(call.body)?;
    let span = window(date(from)?, date(to)?)?;
    let (today, _) = today(call, tx)?;
    let params = [
        org(who),
        text(&span.starts_on().to_string()),
        text(&span.ends_on().to_string()),
        reaching(who, Word::Read)?,
    ];
    let mut counts = Vec::new();
    let mut cache = Holding::new();
    for row in tx.run(jobs::BOARD, &params)? {
        let id = plain(row.first());
        let days = job_days(&row, today)?;
        let needed = tx.run(REQUIRED_SQL, &[org(who), text(&id)])?;
        let (mut seated, mut not_valid, mut expiring) = (0, 0, 0);
        for seat in tx.run(seats::LIST, &[org(who), text(&id)])? {
            let Some(Value::Text(worker)) = seat.get(3) else {
                continue;
            };
            let judged = judge(
                &needed,
                &plain(seat.get(2)),
                holding(who, tx, &mut cache, worker)?,
                today,
                days,
            )?;
            seated += 1;
            match chip(&judged) {
                Chip::NotValid => not_valid += 1,
                Chip::Expiring => expiring += 1,
                Chip::Valid => {}
            }
        }
        let fields = vec![
            ("seated", Value::Int(seated)),
            ("not_valid", Value::Int(not_valid)),
            ("expiring", Value::Int(expiring)),
        ];
        counts.push(Record { id: Id(id), fields });
    }
    Ok(json::page(&counts, &[]))
}

fn need(of: &str, field: &'static str, need: &Judged) -> Record {
    let column = |at: usize| {
        need.document
            .as_ref()
            .and_then(|row| row.get(at))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let fields = vec![
        (field, text(of)),
        ("type", text(&need.key)),
        ("standing", text(need.standing.name())),
        ("document_id", column(0)),
        ("expires_on", column(EXPIRES)),
        ("number", column(NUMBERED)),
        ("issued_on", column(NUMBERED + 1)),
        ("link", column(NUMBERED + 2)),
    ];
    Record {
        id: Id(format!("{of}/{}", need.key)),
        fields,
    }
}

fn types_of(needed: &[Row], title: &str) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for row in needed {
        let (for_title, key) = (plain(row.first()), plain(row.get(1)));
        if (for_title.is_empty() || for_title == title) && !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}
