use std::collections::{BTreeMap, BTreeSet};

use openworks_core::{Call, Declaration, Fail, Mount, NotificationKind, Reach, Right, Role, Row, Tx, Value, Who};
use openworks_db::approvals::KIND;
use openworks_db::notifications::{
    ADD, CLASHING, DECIDED, DOUBLE_BOOKED, GRANTED, LIST as LIST_SQL, LIVE, MENTIONED, PEOPLE, READ as READ_SQL,
    READ_ALL as READ_ALL_SQL, RESOLVE, SEATED, WAITING,
};

use crate::clients::{changed, org};
use crate::files::lines;
use crate::projects::{plain, text};

/// Lists the caller's live items newest first after a first line of how many are unread, a `id kind what why link at read_at` line each, tab-separated.
pub const LIST: Declaration = openworks_core::read!("list", needs: Read, queries: [LIST_SQL], list);

/// Marks the caller's item with the body's id read; answers its id.
pub const READ: Declaration = openworks_core::write!("read", needs: Read, queries: [READ_SQL], read);

/// Marks every live item of the caller read; answers how many were unread.
pub const READ_ALL: Declaration = openworks_core::write!("read-all", needs: Read, queries: [READ_ALL_SQL], read_all);

pub(crate) const SYNC: &[&str] = &[
    LIVE,
    ADD,
    RESOLVE,
    PEOPLE,
    SEATED,
    CLASHING,
    DOUBLE_BOOKED,
    MENTIONED,
    WAITING,
    GRANTED,
    DECIDED,
    KIND,
];

const WORKER_CLASH: &str = "a worker on two jobs the same day";

const EQUIPMENT_CLASH: &str = "equipment booked twice on the same days";

struct Due {
    kind: NotificationKind,
    what: String,
    link: String,
}

type Dues = BTreeMap<(String, String), Due>;

fn list(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let rows = tx.run(LIST_SQL, &[org(who), text(&who.person.0)])?;
    let unread = rows.iter().filter(|row| row.get(6) == Some(&Value::Null)).count();
    if rows.is_empty() {
        return Ok(unread.to_string());
    }
    Ok(format!("{unread}\n{}", lines(&rows)))
}

fn read(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    changed(tx.run(
        READ_SQL,
        &[
            org(who),
            text(&who.person.0),
            text(call.body.trim()),
            Value::Int(call.at),
        ],
    )?)
}

fn read_all(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let read = tx.run(READ_ALL_SQL, &[org(who), text(&who.person.0), Value::Int(call.at)])?;
    Ok(read.len().to_string())
}

pub(crate) fn sync(call: &Call, tx: &mut dyn Tx) -> Result<Vec<String>, Fail> {
    let who = call.who;
    let due = due(call, tx)?;
    let live: BTreeSet<(String, String)> = tx
        .run(LIVE, &[org(who)])?
        .iter()
        .map(|row| (plain(row.first()), plain(row.get(1))))
        .collect();
    for (person, cause) in &live {
        if !due.contains_key(&(person.clone(), cause.clone())) {
            tx.run(RESOLVE, &[org(who), text(person), text(cause), Value::Int(call.at)])?;
        }
    }
    let mut added = Vec::new();
    for ((person, cause), item) in due {
        if live.contains(&(person.clone(), cause.clone())) {
            continue;
        }
        let row = vec![
            text(&(call.fresh)().0),
            text(&person),
            text(item.kind.name()),
            text(&cause),
            text(&item.what),
            text(item.kind.why()),
            text(&item.link),
        ];
        tx.run(ADD, &[&[org(who)][..], &row, &[Value::Int(call.at)]].concat())?;
        added.push(lines(&[row]));
    }
    Ok(added)
}

fn due(call: &Call, tx: &mut dyn Tx) -> Result<Dues, Fail> {
    let who = call.who;
    let people: Vec<(String, Role)> = tx
        .run(PEOPLE, &[org(who)])?
        .iter()
        .filter_map(|row| Some((plain(row.first()), Role::named(&plain(row.get(1)))?)))
        .collect();
    let mut due = Dues::new();
    waiting(call, tx, &mut due)?;
    clashes(who, tx, &people, &mut due)?;
    for seat in tx.run(SEATED, &[org(who)])? {
        let [seat, job, title, person] = cells(&seat);
        let what = format!("seat {title}");
        due.insert(
            (person, format!("seat:{seat}")),
            item(NotificationKind::Assigned, what, &format!("/jobs/{job}")),
        );
    }
    for note in tx.run(MENTIONED, &[org(who)])? {
        let [approval, kind, subject, person] = cells(&note);
        let what = format!("a note on the {kind} approval of {subject}");
        let link = format!("/approvals/{approval}");
        due.insert(
            (person, format!("mention:{approval}")),
            item(NotificationKind::Mentioned, what, &link),
        );
    }
    Ok(due)
}

fn waiting(call: &Call, tx: &mut dyn Tx, due: &mut Dues) -> Result<(), Fail> {
    let who = call.who;
    let granted: BTreeSet<(String, String)> = tx
        .run(GRANTED, &[org(who)])?
        .iter()
        .map(|row| (plain(row.first()), plain(row.get(1))))
        .collect();
    let mut rights = BTreeMap::new();
    for row in tx.run(WAITING, &[org(who)])? {
        let [id, kind, subject, person, role] = cells(&row);
        if !rights.contains_key(&kind) {
            let needs = match crate::approvals::needs(call, tx, &kind) {
                Ok(right) => Some(right),
                Err(Fail::Invalid(_)) => None,
                Err(fail) => return Err(fail),
            };
            rights.insert(kind.clone(), needs);
        }
        let (Some(Some(needs)), Some(role)) = (rights.get(&kind), Role::named(&role)) else {
            continue;
        };
        let holds =
            role != Role::Viewer && (role.holds(*needs) || granted.contains(&(person.clone(), needs.key().to_owned())));
        let reaches = role != Role::Member || !needs.scoped() || matches!(row.get(5), Some(Value::Int(on)) if *on > 0);
        if holds && reaches {
            let issues = plain(row.get(6));
            let what = if issues.is_empty() {
                format!("{kind} approval of {subject}")
            } else {
                format!("{kind} approval of {subject}: {issues}")
            };
            due.insert(
                (person, format!("approval:{id}")),
                item(NotificationKind::Waiting, what, &format!("/approvals/{id}")),
            );
        }
    }
    for row in tx.run(DECIDED, &[org(who)])? {
        let [id, kind, subject, state, person] = cells(&row);
        let what = format!("{kind} approval of {subject} {state}");
        due.insert(
            (person, format!("decided:{id}")),
            item(NotificationKind::Decided, what, &format!("/approvals/{id}")),
        );
    }
    Ok(())
}

fn clashes(who: &Who, tx: &mut dyn Tx, people: &[(String, Role)], due: &mut Dues) -> Result<(), Fail> {
    let mut clashing = Vec::new();
    for clash in tx.run(CLASHING, &[org(who)])? {
        let [job, _] = cells(&clash);
        clashing.push((format!("clash:{job}"), job, Right::Plan, WORKER_CLASH));
    }
    for clash in tx.run(DOUBLE_BOOKED, &[org(who)])? {
        let [booking, job, _] = cells(&clash);
        clashing.push((format!("equipment:{booking}"), job, Right::Equipment, EQUIPMENT_CLASH));
    }
    for (cause, job, right, what) in clashing {
        for person in holding(people, right) {
            let link = format!("/jobs/{job}");
            due.insert(
                (person, cause.clone()),
                item(NotificationKind::Clash, what.to_owned(), &link),
            );
        }
    }
    Ok(())
}

fn holding(people: &[(String, Role)], right: Right) -> impl Iterator<Item = String> + '_ {
    people
        .iter()
        .filter(move |(_, role)| role.holds(right))
        .map(|(person, _)| person.clone())
}

fn item(kind: NotificationKind, what: String, link: &str) -> Due {
    Due {
        kind,
        what,
        link: link.to_owned(),
    }
}

fn cells<const N: usize>(row: &Row) -> [String; N] {
    std::array::from_fn(|at| plain(row.get(at)))
}

pub(crate) fn mount() -> Mount {
    Mount::new("/notifications", "notifications")
        .operation(&LIST, Reach::Org)
        .operation(&READ, Reach::Org)
        .operation(&READ_ALL, Reach::Org)
}
