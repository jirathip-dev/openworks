use openworks_core::{
    Approval, Call, Change, Declaration, Fail, Mount, Reach, Right, Scope, Tx, Value, Via, Who, Word,
};
use openworks_db::approvals::{
    DECIDE as DECIDE_SQL, KIND, OPEN, PENDING as PENDING_SQL, PROPOSE, RECENT as RECENT_SQL, REOPEN,
    REQUEST as REQUEST_SQL, RESET as RESET_SQL, SAVE_KIND as SAVE_KIND_SQL,
};
use openworks_db::attachments::FIND as FILE;
use openworks_db::projects::GET as PROJECT;
use openworks_db::{jobs, manpower as requests, seats, workers};

use crate::files::lines;
use crate::projects::{plain, project, reaching};

/// Adds a company's own kind of approval from a body of its key and the declared right that decides it, then `signature` when a yes needs a signature file.
pub const SAVE_KIND: Declaration =
    openworks_core::write!("save-kind", needs: Settings, queries: [SAVE_KIND_SQL], save_kind);

/// Asks for an approval from a body of `kind subject [project]`, the subject any record by reference, then a note line.
pub const REQUEST: Declaration =
    openworks_core::create!("request", needs: Write, queries: [KIND, PROJECT, REQUEST_SQL], request);

/// Decides a pending approval someone else asked for from a body of `id yes|no [signature file]`, then a note line, holding its kind's right on its project; an assistant only proposes; a manpower request's yes makes its seats.
pub const DECIDE: Declaration = openworks_core::write!(
    "decide",
    needs: Write,
    queries: [
        OPEN,
        KIND,
        PROJECT,
        FILE,
        PROPOSE,
        DECIDE_SQL,
        requests::GET,
        requests::MOVE,
        requests::DAYS,
        requests::LINES,
        requests::LINK,
        jobs::GET,
        workers::GET,
        seats::HELD,
        seats::ADD,
        seats::ADD_DAY,
    ],
    decide
);

/// Resets the approved approval with the body's id to none, so its subject may be asked for again.
pub const RESET: Declaration = openworks_core::write!("reset", needs: Settings, queries: [RESET_SQL], reset);

/// Lists the pending approvals, a `id kind subject asked_by note proposed proposed_note issues` line each, `issues` a manpower request's open ones, tab-separated.
pub const PENDING: Declaration = openworks_core::read!("pending", needs: Read, queries: [PENDING_SQL], pending);

/// Lists the latest decisions, a `id kind subject state decided_by note signature` line each, tab-separated.
pub const RECENT: Declaration = openworks_core::read!("recent", needs: Read, queries: [RECENT_SQL], recent);

struct Rule {
    needs: Right,
    signature: bool,
}

fn save_kind(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let (key, right, signature) = match call.body.split_whitespace().collect::<Vec<_>>()[..] {
        [key, right] => (key, right, false),
        [key, right, "signature"] => (key, right, true),
        _ => {
            return Err(Fail::Invalid(
                "a kind is a key and the right that decides it, then `signature` when a yes needs one".to_owned(),
            ));
        }
    };
    if kinds(call).any(|kind| kind.key == key) {
        return Err(Fail::Invalid(format!("a pack holds the kind {key}")));
    }
    let right = declared(call, right)?;
    tx.run(
        SAVE_KIND_SQL,
        &[org(call.who), text(key), text(yes_no(signature)), text(right.key())],
    )?;
    Ok(key.to_owned())
}

fn request(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let (head, note) = split(call.body)?;
    let (kind, subject, on) = match head[..] {
        [kind, subject] => (kind, subject, Value::Null),
        [kind, subject, on] => (
            kind,
            subject,
            text(&plain(project(call.who, tx, on, Word::Read)?.first())),
        ),
        _ => return Err(Fail::Invalid("a request needs a kind and a subject".to_owned())),
    };
    core_kind(kind)?;
    rule(call, tx, kind)?;
    let id = (call.fresh)().0;
    let asked = tx.run(
        REQUEST_SQL,
        &[
            org(call.who),
            text(&id),
            text(kind),
            text(subject),
            text(&call.who.person.0),
            Value::Int(call.at),
            text(note),
            on,
        ],
    )?;
    if asked.is_empty() {
        return Err(Fail::Invalid(format!(
            "{kind} on {subject} is pending or approved already"
        )));
    }
    Ok(id)
}

fn decide(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let (head, note) = split(call.body)?;
    let (id, yes, signature) = match head[..] {
        [id, "yes"] => (id, true, None),
        [id, "yes", file] => (id, true, Some(file)),
        [id, "no"] => (id, false, None),
        _ => return Err(Fail::Invalid("a decision is an id, then yes or no".to_owned())),
    };
    if !yes && note.is_empty() {
        return Err(Fail::Invalid("a no needs a note".to_owned()));
    }
    let (kind, on, subject) = open(who, tx, id)?;
    let rule = rule(call, tx, &kind)?;
    match who.holds(rule.needs) {
        None => return Err(Fail::Needs(rule.needs.into())),
        Some(Scope::Own) => drop(project(who, tx, &plain(Some(&on)), rule.needs)?),
        Some(Scope::All) => {}
    }
    let answer = yes_no(yes);
    if who.via == Via::Assistant {
        tx.run(
            PROPOSE,
            &[org(who), text(id), text(answer), text(&who.person.0), text(note)],
        )?;
        return Ok(format!("{id} proposed {answer}"));
    }
    match (rule.signature && yes, signature) {
        (true, None) => return Err(Fail::Invalid(format!("{kind} needs a signature file"))),
        (false, Some(_)) => return Err(Fail::Invalid("this decision takes no signature file".to_owned())),
        (_, Some(file)) if tx.run(FILE, &[org(who), text(file)])?.is_empty() => {
            return Err(Fail::Invalid(format!("no file {file}")));
        }
        _ => {}
    }
    let state = if yes { "approved" } else { "rejected" };
    tx.run(
        DECIDE_SQL,
        &[
            org(who),
            text(id),
            text(state),
            text(&who.person.0),
            Value::Int(call.at),
            text(note),
            signature.map_or(Value::Null, text),
        ],
    )?;
    if kind == crate::manpower::KIND.key {
        crate::manpower::decided(call, tx, &subject, yes)?;
    }
    Ok(format!("{id} {state}"))
}

fn open(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<(String, Value, String), Fail> {
    match tx.run(OPEN, &[org(who), text(id)])?.first().map(Vec::as_slice) {
        Some([_, _, Value::Text(asker), _]) if *asker == who.person.0 => {
            Err(Fail::Invalid("you asked for it, so someone else decides it".to_owned()))
        }
        Some([Value::Text(kind), on, _, Value::Text(subject)]) => Ok((kind.clone(), on.clone(), subject.clone())),
        None => Err(Fail::NotFound),
        Some(_) => Err(Fail::Store(
            "a pending approval row is its kind, project, requester and subject".to_owned(),
        )),
    }
}

fn reset(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let id = call.body.trim();
    if tx
        .run(RESET_SQL, &[org(call.who), text(id), text(crate::manpower::KIND.key)])?
        .is_empty()
    {
        return Err(Fail::Invalid(format!(
            "{id} is not approved, or is a manpower request's"
        )));
    }
    Ok(id.to_owned())
}

pub(crate) fn reopen(tx: &mut dyn Tx, change: &Change) -> Result<(), Fail> {
    for version in &change.kept {
        tx.run(
            REOPEN,
            &[Value::Text(change.org.0.clone()), Value::Text(version.id.0.clone())],
        )?;
    }
    Ok(())
}

fn pending(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    Ok(lines(
        &tx.run(PENDING_SQL, &[org(call.who), reaching(call.who, Word::Read)?])?,
    ))
}

fn recent(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    Ok(lines(
        &tx.run(RECENT_SQL, &[org(call.who), reaching(call.who, Word::Read)?])?,
    ))
}

pub(crate) fn needs(call: &Call, tx: &mut dyn Tx, key: &str) -> Result<Right, Fail> {
    rule(call, tx, key).map(|rule| rule.needs)
}

fn rule(call: &Call, tx: &mut dyn Tx, key: &str) -> Result<Rule, Fail> {
    if let Some(kind) = kinds(call).find(|kind| kind.key == key) {
        return Ok(Rule {
            needs: kind.needs,
            signature: kind.signature,
        });
    }
    match tx.run(KIND, &[org(call.who), text(key)])?.first().map(Vec::as_slice) {
        Some([Value::Text(signature), Value::Text(right)]) => Ok(Rule {
            needs: declared(call, right)?,
            signature: signature == "yes",
        }),
        None => Err(Fail::Invalid(format!("no approval kind {key}"))),
        Some(_) => Err(Fail::Store(
            "an approval kind row is its signature and right".to_owned(),
        )),
    }
}

fn kinds<'a>(call: &'a Call) -> impl Iterator<Item = &'a Approval> {
    call.approvals.iter().chain([&crate::manpower::KIND])
}

fn core_kind(key: &str) -> Result<(), Fail> {
    if key == crate::manpower::KIND.key {
        return Err(Fail::Invalid(format!(
            "{key} is asked for and closed by its own request"
        )));
    }
    Ok(())
}

fn declared(call: &Call, key: &str) -> Result<Right, Fail> {
    call.rights
        .iter()
        .copied()
        .find(|right| right.key() == key)
        .ok_or_else(|| Fail::Invalid(format!("no right {key}")))
}

fn split(body: &str) -> Result<(Vec<&str>, &str), Fail> {
    let (head, note) = body.split_once('\n').unwrap_or((body, ""));
    let note = note.trim();
    if note.contains(char::is_control) {
        return Err(Fail::Invalid("a note is one line".to_owned()));
    }
    Ok((head.split_whitespace().collect(), note))
}

const fn yes_no(yes: bool) -> &'static str {
    if yes { "yes" } else { "no" }
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn org(who: &Who) -> Value {
    Value::Text(who.org.0.clone())
}

pub(crate) fn mount() -> Mount {
    Mount::new("/approvals", "approvals")
        .operation(&SAVE_KIND, Reach::Org)
        .operation(&REQUEST, Reach::Org)
        .operation(&DECIDE, Reach::Org)
        .operation(&RESET, Reach::Org)
        .operation(&PENDING, Reach::Org)
        .operation(&RECENT, Reach::Org)
}
