use openworks_core::{
    Answer, Answered, Approval, Checklist, Extension, Fail, Finding, Hook, Id, Inspecting, Item, ItemKind, Mount, Pack,
    Print, Reach, Right, Takes, Tx, Type, Value, Who,
};

/// Counts the changes in each org's event log.
pub const CHANGES: &str = "select org_id, count(*) from works.events where org_id = $1 group by org_id";

pub(crate) const FILLED: &str = "select l.line_id, count(t.worker_id) from works.manpower_request_lines l left join works.manpower_request_seats s on s.org_id = l.org_id and s.line_id = l.line_id left join works.seats t on t.org_id = s.org_id and t.seat_id = s.seat_id where l.org_id = $1 group by l.line_id";

pub(crate) const LINE: Extension = Extension {
    record: "manpower_request_lines",
    key: "example",
    fields: &[("filled", Type::Int)],
    queries: &[FILLED],
    extend: filled,
};

pub(crate) const EXTENSION: Extension = Extension {
    record: "orgs",
    key: "example",
    fields: &[("changes", Type::Int)],
    queries: &[CHANGES],
    extend: changes,
};

/// Answers who is calling, under `/example/whoami`.
pub const WHOAMI: openworks_core::Declaration =
    openworks_core::closed!("whoami", needs: Read, |who, _| Ok(who.person.0.clone()));

/// Who may hand a finished job over.
pub const HANDOVER: Right = Right::Pack("example.handover");

/// Refuses a change whose body is longer than this many bytes.
pub const LONGEST: usize = 4096;

const CHECKLIST: Checklist = Checklist {
    key: "example.handover",
    name: "Handover",
    version: 1,
    items: &[
        Item {
            key: "clear",
            kind: "pass_fail",
            label: "Area left clear",
            guidance: "",
        },
        Item {
            key: "filled",
            kind: "example.percent",
            label: "Store filled, %",
            guidance: "Read the gauge",
        },
        Item {
            key: "seen",
            kind: "photo",
            label: "Photo of the area",
            guidance: "",
        },
    ],
};

const SHORT: &str = "#set document(title: \"Handover \" + data.number)\n#data.number #data.template\n\n#for item in data.items [#item.label: #item.answer #for flag in item.flags [(#flag.flag)] \\ ]";

/// The example pack: one right, two extensions, one hook, approval kind, route, print, item kind, checklist and check.
pub fn pack() -> Pack {
    Pack {
        rights: vec![HANDOVER],
        extensions: vec![&EXTENSION, &LINE],
        hooks: vec![Box::new(Bounded)],
        approvals: vec![Approval {
            key: "example.handover",
            needs: HANDOVER,
            signature: true,
        }],
        mounts: vec![Mount::new("/example", "example").operation(&WHOAMI, Reach::Org)],
        prints: vec![
            Print {
                key: "example.summary",
                record: "orgs",
                template: "#data.name: #data.ext.example.changes changes",
            },
            Print {
                key: "example.inspection",
                record: "inspections",
                template: SHORT,
            },
        ],
        inspecting: Inspecting {
            kinds: vec![ItemKind {
                key: "example.percent",
                takes: Takes::Number,
            }],
            checklists: vec![CHECKLIST],
            checks: vec![within],
        },
        apps: Vec::new(),
    }
}

struct Bounded;

impl Hook for Bounded {
    fn before_commit(&self, change: &openworks_core::Change) -> Result<(), Fail> {
        if change.body.len() > LONGEST {
            return Err(Fail::Invalid(format!("a change body is at most {LONGEST} bytes")));
        }
        Ok(())
    }
}

fn changes(who: &Who, tx: &mut dyn Tx, _: &[Id]) -> Result<Vec<(Id, Vec<Value>)>, Fail> {
    let rows = tx.run(CHANGES, &[Value::Text(who.org.0.clone())])?;
    rows.into_iter()
        .map(|row| match <[Value; 2]>::try_from(row) {
            Ok([Value::Text(org), count]) => Ok((Id(org), vec![count])),
            _ => Err(Fail::Store("a change count row is its org and count".to_owned())),
        })
        .collect()
}

fn filled(who: &Who, tx: &mut dyn Tx, ids: &[Id]) -> Result<Vec<(Id, Vec<Value>)>, Fail> {
    let rows = tx.run(FILLED, &[Value::Text(who.org.0.clone())])?;
    let mut lines = Vec::new();
    for row in rows {
        match <[Value; 2]>::try_from(row) {
            Ok([Value::Text(line), count]) if ids.iter().any(|id| id.0 == line) => lines.push((Id(line), vec![count])),
            Ok([Value::Text(_), _]) => {}
            _ => return Err(Fail::Store("a filled row is its line and count".to_owned())),
        }
    }
    Ok(lines)
}

fn within(answered: &Answered) -> Finding {
    match (answered.kind, answered.answer) {
        ("example.percent", Answer::Number(n)) if !(0.0..=100.0).contains(&n) => {
            Finding::Refused("a percent is from 0 to 100".to_owned())
        }
        ("example.percent", Answer::Number(n)) if answered.checklist == CHECKLIST.key && n < 20.0 => {
            Finding::Flagged("under 20%: tell the site lead".to_owned())
        }
        _ => Finding::Fine,
    }
}
