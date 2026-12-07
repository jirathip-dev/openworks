use openworks_core::{Call, Declaration, Fail, Mount, Needs, Reach, Record, Right, Row, Tx, Value, Who, Window, Word};
use openworks_db::equipment::{
    ADD, BOOK, BOOKING, CANCEL as CANCEL_SQL, CLASHES, FILL, GET_NEED, LIST as LIST_SQL, LOCK, MOVE as MOVE_SQL,
    NEED as NEED_SQL, NEEDS as NEEDS_SQL, RELEASE, RESTORE as RESTORE_SQL, RETIRE as RETIRE_SQL, SAVE as SAVE_SQL,
    SWAP as SWAP_SQL, TIMELINE as TIMELINE_SQL,
};
use openworks_db::{jobs::GET as JOB, tasks::GET as TASK};

use crate::clients::{changed, lines, named, optional, org, retired, stamp, unstamp};
use crate::jobs::{date, job, window};
use crate::projects::{first, plain, reaching, records, text};

/// Lists every bookable thing by tag, the retired ones when the body is `yes`, as records of kind `equipment`.
pub const LIST: Declaration =
    openworks_core::list!("list", needs: Read, record: "equipment", queries: [LIST_SQL], list);

/// Saves a bookable thing from `id` (empty adds one), `tag`, `name`, `kind`, `place`, `holder_job_id` and `status` (`in_service`, the default, or `out_of_service`) lines; answers its id.
pub const SAVE: Declaration =
    openworks_core::create!("save", right: Right::Equipment, queries: [JOB, ADD, SAVE_SQL], save);

/// Retires the thing with the body's id: no list shows it unless asked for the retired ones.
pub const RETIRE: Declaration = openworks_core::write!("retire", needs: Settings, queries: [RETIRE_SQL], retire);

/// Restores the retired thing with the body's id.
pub const RESTORE: Declaration = openworks_core::write!("restore", needs: Settings, queries: [RESTORE_SQL], restore);

/// Books a thing from `equipment_id`, `job_id`, `task_id` (empty books the whole job), `starts_on` and `ends_on` lines, even over another live booking of it, which the timeline marks as a clash; answers the booking's id.
pub const BOOK_THING: Declaration =
    openworks_core::create!("book", right: Right::Equipment, queries: [JOB, TASK, LOCK, BOOK], book);

/// Fills the open need on the body's `need_id` line with the thing of its kind on the `equipment_id` line, booked for the need's job, task and days; answers the booking's id.
pub const FILL_NEED: Declaration =
    openworks_core::create!("fill", right: Right::Equipment, queries: [GET_NEED, JOB, TASK, LOCK, BOOK, FILL], fill);

/// Cancels the live booking with the body's id; a need it filled is open again.
pub const CANCEL: Declaration =
    openworks_core::write!("cancel", right: Right::Equipment, queries: [BOOKING, JOB, CANCEL_SQL, RELEASE], cancel);

/// Swaps the live booking on the body's `booking_id` line onto the in-service thing of the same kind on its `equipment_id` line, refused unless no live booking of that thing meets the booking's days.
pub const SWAP: Declaration =
    openworks_core::write!("swap", right: Right::Equipment, queries: [BOOKING, JOB, LOCK, CLASHES, SWAP_SQL], swap);

/// Moves the live booking on the body's `booking_id` line to the days on its `starts_on` and `ends_on` lines; the timeline marks it again by its new days.
pub const MOVE: Declaration =
    openworks_core::write!("move", right: Right::Equipment, queries: [BOOKING, JOB, MOVE_SQL], move_to);

/// Adds a need of a kind of thing from `job_id`, `task_id` (empty for the whole job), `kind`, `starts_on` and `ends_on` lines; answers its id.
pub const NEED: Declaration = openworks_core::create!("need", right: Right::Plan, queries: [JOB, TASK, NEED_SQL], need);

/// Lists the needs no booking fills yet, by first day, as records of kind `equipment_needs`.
pub const NEEDS: Declaration =
    openworks_core::list!("needs", needs: Read, record: "equipment_needs", queries: [NEEDS_SQL], needs);

/// Lists the live bookings that meet the days from the body's `from` line to its `to` line, thing by thing by tag, as records of kind `equipment_bookings`, each with `clash` 1 when another live booking of its thing meets its days.
pub const TIMELINE: Declaration = openworks_core::list!(
    "timeline",
    needs: Read,
    record: "equipment_bookings",
    queries: [TIMELINE_SQL],
    timeline,
);

const FIELDS: [&str; 6] = ["tag", "name", "kind", "place", "holder_job_id", "status"];

const BOOKED: [&str; 6] = ["equipment_id", "job_id", "task_id", "starts_on", "ends_on", "clash"];

const NEEDED: [&str; 5] = ["job_id", "task_id", "kind", "starts_on", "ends_on"];

const TAG: usize = 1;
const KIND: usize = 3;
const STATUS: usize = 6;

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    records(tx.run(LIST_SQL, &[org(who), retired(body)?])?, &FIELDS)
}

fn retire(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    stamp(call, tx, RETIRE_SQL)
}

fn restore(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    unstamp(call, tx, RESTORE_SQL)
}

fn needs(who: &Who, tx: &mut dyn Tx, _: &str) -> Result<Vec<Record>, Fail> {
    records(tx.run(NEEDS_SQL, &[org(who), reaching(who, seen(who))?])?, &NEEDED)
}

fn timeline(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let [from, to] = lines(body)?;
    records(bookings(who, tx, from, to, seen(who))?, &BOOKED)
}

fn seen(who: &Who) -> Needs {
    match who.holds(Right::Equipment) {
        Some(_) => Needs::Right(Right::Equipment),
        None => Needs::Word(Word::Read),
    }
}

pub(crate) fn bookings(
    who: &Who,
    tx: &mut dyn Tx,
    from: &str,
    to: &str,
    needs: impl Into<Needs>,
) -> Result<Vec<Row>, Fail> {
    let days = window(date(from)?, date(to)?)?;
    let params = [
        org(who),
        text(&days.starts_on().to_string()),
        text(&days.ends_on().to_string()),
        reaching(who, needs)?,
    ];
    tx.run(TIMELINE_SQL, &params)
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [id, tag, name, kind, place, holder, status] = lines(call.body)?;
    if tag.is_empty() {
        return Err(Fail::Invalid("a tag is needed".to_owned()));
    }
    if !holder.is_empty() {
        job(who, tx, holder, Right::Equipment)?;
    }
    let status = match status {
        "" | "in_service" => "in_service",
        "out_of_service" => "out_of_service",
        _ => return Err(Fail::Invalid("status is in_service or out_of_service".to_owned())),
    };
    let adds = id.is_empty();
    let id = if adds { (call.fresh)().0 } else { id.to_owned() };
    let params = [
        org(who),
        text(&id),
        text(tag),
        named(name)?,
        text(kind),
        text(place),
        optional(holder),
        text(status),
    ];
    if adds {
        tx.run(ADD, &params)?;
        Ok(id)
    } else {
        changed(tx.run(SAVE_SQL, &params)?)
    }
}

fn book(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [equipment, job_id, task, starts_on, ends_on] = lines(call.body)?;
    let days = window(date(starts_on)?, date(ends_on)?)?;
    let at = For::new(call.who, tx, job_id, task, Right::Equipment)?;
    booked(call, tx, equipment, &at, days, None)
}

fn fill(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [need_id, equipment] = lines(call.body)?;
    let need = first(tx.run(GET_NEED, &[org(call.who), text(need_id)])?)?;
    if need.get(6) != Some(&Value::Null) {
        return Err(Fail::Invalid(format!("need {need_id} is booked")));
    }
    let at = For::new(call.who, tx, &plain(need.get(1)), &plain(need.get(2)), Right::Equipment)?;
    let days = window(date(&plain(need.get(4)))?, date(&plain(need.get(5)))?)?;
    let booking = booked(call, tx, equipment, &at, days, need.get(KIND))?;
    changed(tx.run(FILL, &[org(call.who), text(need_id), text(&booking)])?)?;
    Ok(booking)
}

fn cancel(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let id = call.body.trim();
    live(call, tx, id)?;
    let cancelled = changed(tx.run(CANCEL_SQL, &[org(call.who), text(id)])?)?;
    tx.run(RELEASE, &[org(call.who), text(id)])?;
    Ok(cancelled)
}

fn swap(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, equipment] = lines(call.body)?;
    let booking = live(call, tx, id)?;
    let current = first(tx.run(LOCK, &[org(call.who), cell(&booking, 1)])?)?;
    let tag = usable(call.who, tx, equipment, current.get(KIND))?;
    let clashes = tx.run(
        CLASHES,
        &[org(call.who), text(equipment), cell(&booking, 4), cell(&booking, 5)],
    )?;
    if let Some(clash) = clashes.first() {
        return Err(Fail::Invalid(format!(
            "{tag} is booked on those days by {}",
            plain(clash.first())
        )));
    }
    changed(tx.run(SWAP_SQL, &[org(call.who), text(id), text(equipment)])?)
}

fn move_to(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, starts_on, ends_on] = lines(call.body)?;
    let days = window(date(starts_on)?, date(ends_on)?)?;
    live(call, tx, id)?;
    let params = [
        org(call.who),
        text(id),
        text(&days.starts_on().to_string()),
        text(&days.ends_on().to_string()),
    ];
    changed(tx.run(MOVE_SQL, &params)?)
}

fn live(call: &Call, tx: &mut dyn Tx, id: &str) -> Result<Row, Fail> {
    let booking = first(tx.run(BOOKING, &[org(call.who), text(id)])?)?;
    job(call.who, tx, &plain(booking.get(2)), Right::Equipment)?;
    if booking.get(6) != Some(&text("booked")) {
        return Err(Fail::Invalid(format!("booking {id} is cancelled")));
    }
    Ok(booking)
}

fn cell(row: &Row, at: usize) -> Value {
    row.get(at).cloned().unwrap_or(Value::Null)
}

fn need(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [job_id, task, kind, starts_on, ends_on] = lines(call.body)?;
    let at = For::new(call.who, tx, job_id, task, Right::Plan)?;
    if kind.is_empty() {
        return Err(Fail::Invalid("a need names a kind".to_owned()));
    }
    let days = window(date(starts_on)?, date(ends_on)?)?;
    let id = (call.fresh)().0;
    let params = [
        org(call.who),
        text(&id),
        text(&at.job),
        at.task,
        text(kind),
        text(&days.starts_on().to_string()),
        text(&days.ends_on().to_string()),
    ];
    tx.run(NEED_SQL, &params)?;
    Ok(id)
}

struct For {
    job: String,
    task: Value,
}

impl For {
    fn new(who: &Who, tx: &mut dyn Tx, job_id: &str, task: &str, needs: Right) -> Result<Self, Fail> {
        job(who, tx, job_id, needs)?;
        if !task.is_empty() {
            let row = first(tx.run(TASK, &[org(who), text(task), reaching(who, needs)?])?)?;
            if plain(row.get(1)) != job_id {
                return Err(Fail::Invalid(format!("task {task} is not on job {job_id}")));
            }
        }
        Ok(Self {
            job: job_id.to_owned(),
            task: optional(task),
        })
    }
}

fn booked(
    call: &Call,
    tx: &mut dyn Tx,
    equipment: &str,
    at: &For,
    days: Window,
    kind: Option<&Value>,
) -> Result<String, Fail> {
    let who = call.who;
    usable(who, tx, equipment, kind)?;
    let id = (call.fresh)().0;
    let params = [
        org(who),
        text(&id),
        text(equipment),
        text(&at.job),
        at.task.clone(),
        text(&days.starts_on().to_string()),
        text(&days.ends_on().to_string()),
    ];
    tx.run(BOOK, &params)?;
    Ok(id)
}

fn usable(who: &Who, tx: &mut dyn Tx, equipment: &str, kind: Option<&Value>) -> Result<String, Fail> {
    let thing = first(tx.run(LOCK, &[org(who), text(equipment)])?)?;
    let tag = plain(thing.get(TAG));
    if thing.get(STATUS) != Some(&text("in_service")) {
        return Err(Fail::Invalid(format!("{tag} is out of service")));
    }
    if let Some(kind) = kind.filter(|kind| thing.get(KIND) != Some(*kind)) {
        return Err(Fail::Invalid(format!("{tag} is not a {}", plain(Some(kind)))));
    }
    Ok(tag)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/equipment", "equipment")
        .operation(&LIST, Reach::Org)
        .operation(&SAVE, Reach::Org)
        .operation(&RETIRE, Reach::Org)
        .operation(&RESTORE, Reach::Org)
        .operation(&BOOK_THING, Reach::Org)
        .operation(&FILL_NEED, Reach::Org)
        .operation(&CANCEL, Reach::Org)
        .operation(&SWAP, Reach::Org)
        .operation(&MOVE, Reach::Org)
        .operation(&NEED, Reach::Org)
        .operation(&NEEDS, Reach::Org)
        .operation(&TIMELINE, Reach::Org)
}
