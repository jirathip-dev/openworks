use openworks_core::{Call, Declaration, Fail, Mount, Needs, Reach, Record, Right, Row, Tx, Value, Who, Word};
use openworks_db::approvals::{KIND, PENDING};
use openworks_db::deliveries::DUE;
use openworks_db::equipment::{NEEDS, TIMELINE};
use openworks_db::jobs::BOARD;
use openworks_db::reports::{RAISED, SHIFTS, UNDECIDED};
use openworks_db::seats::{BOOKED, LIST as SEATS};
use openworks_db::tasks::LIST as TASKS;

use crate::clients::{lines, org};
use crate::files::lines as tabbed;
use crate::projects::{plain, reaching, text};

/// Reads what the caller has to do over the body's `from` and `to` day lines, a `kind id detail` line each, tab-separated: `open_seat` and `clash` on a job starting in those days (its start) or with a worker's reported hours overlapping on one of them (that day), `equipment_clash` on a live booking meeting those days that another live booking of its thing meets (its first day), `draft` and `submitted` on a report up to `to` (its day), `approval` on one of a known kind waiting on them (its kind), `delivery` planned for them to drive in those days (its day).
pub const GET: Declaration = openworks_core::read!(
    "get",
    needs: Read,
    queries: [BOARD, TASKS, SEATS, BOOKED, NEEDS, TIMELINE, RAISED, SHIFTS, UNDECIDED, PENDING, KIND, DUE],
    get,
);

fn get(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let jobs = crate::board::board(who, tx, call.body)?;
    let [from, to] = lines(call.body)?;
    let mut items: Vec<Row> = Vec::new();
    if may(who, Right::Plan) {
        for job in &jobs {
            let starts = plain(field(job, "planned_start"));
            if starts.as_str() < from {
                continue;
            }
            for (kind, count) in [("open_seat", "open_seats"), ("clash", "clashes")] {
                if matches!(field(job, count), Some(Value::Int(n)) if *n > 0) {
                    items.push(vec![text(kind), text(&job.id.0), text(&starts)]);
                }
            }
        }
        for (job, _, day) in crate::board::clashing(&tx.run(SHIFTS, &[org(who), text(from), text(to)])?)? {
            let shown = jobs.iter().any(|record| record.id.0 == job);
            let listed = items
                .iter()
                .any(|item| item.first() == Some(&text("clash")) && item.get(1) == Some(&text(&job)));
            if shown && !listed {
                items.push(vec![text("clash"), text(&job), text(&day)]);
            }
        }
    }
    if may(who, Right::Equipment) {
        for booking in crate::equipment::bookings(who, tx, from, to, Right::Equipment)? {
            if cell(&booking, 6) == Value::Int(1) {
                items.push(vec![text("equipment_clash"), cell(&booking, 0), cell(&booking, 4)]);
            }
        }
    }
    for report in tx.run(UNDECIDED, &[org(who), text(to), reaching(who, Word::Read)?])? {
        let (kind, needs) = match plain(report.get(3)).as_str() {
            "draft" => ("draft", Needs::Word(Word::Write)),
            _ => ("submitted", Needs::Right(Right::Approve)),
        };
        if may(who, needs) {
            items.push(vec![text(kind), cell(&report, 0), cell(&report, 2)]);
        }
    }
    for approval in tx.run(PENDING, &[org(who), reaching(who, Word::Read)?])? {
        let kind = plain(approval.get(1));
        match crate::approvals::needs(call, tx, &kind) {
            Ok(right) if may(who, right) => items.push(vec![text("approval"), cell(&approval, 0), text(&kind)]),
            Ok(_) | Err(Fail::Invalid(_)) => {}
            Err(fail) => return Err(fail),
        }
    }
    for delivery in tx.run(DUE, &[org(who), text(&who.person.0), text(from), text(to)])? {
        items.push(vec![text("delivery"), cell(&delivery, 0), cell(&delivery, 1)]);
    }
    Ok(tabbed(&items))
}

fn may(who: &Who, needs: impl Into<Needs>) -> bool {
    who.holds(needs).is_some()
}

fn field<'a>(record: &'a Record, name: &str) -> Option<&'a Value> {
    record
        .fields
        .iter()
        .find(|(field, _)| *field == name)
        .map(|(_, value)| value)
}

fn cell(row: &Row, at: usize) -> Value {
    row.get(at).cloned().unwrap_or(Value::Null)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/today", "today").operation(&GET, Reach::Org)
}
