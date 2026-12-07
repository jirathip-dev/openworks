use std::collections::BTreeMap;

use openworks_core::{Call, Declaration, Fail, Fields, Mount, Reach, Record, Tx, Value, Who, Word};
use openworks_db::reports::{
    ADD_HOURS, ADD_ISSUE, ADD_PHOTO, ADD_PLAN, ADD_PROGRESS, ADD_WEATHER, BUMP, CLEAR_HOURS, CLEAR_ISSUES,
    CLEAR_PHOTOS, CLEAR_PLAN, CLEAR_PROGRESS, CLEAR_WEATHER, GET, PLAN_NOTE, SNAPSHOT,
};
use openworks_db::{jobs, versions};

use crate::Kept;
use crate::clients::{lines, org};
use crate::projects::text;
use crate::reports::{editable, report};
use crate::router::kept::{number, read};

pub(crate) const KEPT: Kept = Kept {
    record: "daily_reports",
    bump: BUMP,
    snapshot: SNAPSHOT,
    steps: &["status", "void_reason"],
    restore,
};

/// Lists the kept versions of the report with the body's id by number, as records of kind `record_versions`.
pub const VERSIONS: Declaration = openworks_core::list!(
    "versions",
    needs: Read,
    record: "record_versions",
    queries: [GET, jobs::GET, versions::LIST],
    list,
);

/// Names each field that differs between two kept versions of a report from `id`, `from` (empty for none) and `to` lines, as records of kind `version_changes`.
pub const DIFF: Declaration = openworks_core::list!(
    "diff",
    needs: Read,
    record: "version_changes",
    queries: [GET, jobs::GET, versions::GET],
    diff,
);

/// Puts back what was entered at an earlier version of a report, from a tab-separated `id` and version-read line, then the version to restore; answers its id.
pub const ROLLBACK: Declaration = openworks_core::write!(
    "rollback",
    needs: Write,
    queries: [
        GET, jobs::GET, versions::GET, BUMP, SNAPSHOT, versions::LATEST, versions::KEEP, CLEAR_HOURS, CLEAR_PROGRESS,
        CLEAR_WEATHER, CLEAR_ISSUES, CLEAR_PHOTOS, CLEAR_PLAN, ADD_HOURS, ADD_PROGRESS, ADD_WEATHER, ADD_ISSUE,
        ADD_PHOTO, ADD_PLAN, PLAN_NOTE,
    ],
    rollback,
);

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    report(who, tx, id, Word::Read)?;
    KEPT.list(who, tx, id)
}

fn diff(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let [id, from, to] = lines(body)?;
    report(who, tx, id, Word::Read)?;
    let from = if from.is_empty() { None } else { Some(number(from)?) };
    KEPT.diff(who, tx, id, from, number(to)?)
}

fn rollback(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [line, to] = lines(call.body)?;
    let (id, read) = read(line)?;
    report(call.who, tx, id, Word::Write)?;
    KEPT.rollback(call, tx, id, read, number(to)?)
}

fn restore(call: &Call, tx: &mut dyn Tx, id: &str, fields: &Fields) -> Result<(), Fail> {
    let who = call.who;
    editable(who, tx, id)?;
    for clear in [
        CLEAR_HOURS,
        CLEAR_PROGRESS,
        CLEAR_WEATHER,
        CLEAR_ISSUES,
        CLEAR_PHOTOS,
        CLEAR_PLAN,
    ] {
        tx.run(clear, &[org(who), text(id)])?;
    }
    for (keys, hours) in fields.rows("hours") {
        let [worker, task, kind] = keys.as_slice() else {
            return Err(broken("hours"));
        };
        let field = |what: &str| fields.at(&[what, worker, task, kind]).map_or(Value::Null, text);
        let pause = fields
            .at(&["break", worker, task, kind])
            .map_or(Ok(Value::Int(0)), int)?;
        let params = [
            org(who),
            text(id),
            text(worker),
            text(task),
            text(kind),
            int(hours)?,
            field("starts"),
            field("ends"),
            pause,
        ];
        tx.run(ADD_HOURS, &params)?;
    }
    for (keys, percent) in fields.rows("progress") {
        let [task] = keys.as_slice() else {
            return Err(broken("progress"));
        };
        tx.run(ADD_PROGRESS, &[org(who), text(id), text(task), int(percent)?])?;
    }
    for (keys, issue) in fields.rows("issues") {
        let [line] = keys.as_slice() else {
            return Err(broken("issues"));
        };
        tx.run(ADD_ISSUE, &[org(who), text(id), int(line)?, text(issue)])?;
    }
    for (keys, task) in fields.rows("photos") {
        let [file] = keys.as_slice() else {
            return Err(broken("photos"));
        };
        tx.run(ADD_PHOTO, &[org(who), text(file), text(id), text(task)])?;
    }
    plan(who, tx, id, fields)?;
    weather(who, tx, id, fields)
}

fn plan(who: &Who, tx: &mut dyn Tx, id: &str, fields: &Fields) -> Result<(), Fail> {
    for (keys, note) in fields.rows("plan") {
        let [task] = keys.as_slice() else {
            return Err(broken("plan"));
        };
        tx.run(ADD_PLAN, &[org(who), text(id), text(task), text(note)])?;
    }
    let note = fields.at(&["plan_note"]).unwrap_or_default();
    tx.run(PLAN_NOTE, &[org(who), text(id), text(note)])?;
    Ok(())
}

fn weather(who: &Who, tx: &mut dyn Tx, id: &str, fields: &Fields) -> Result<(), Fail> {
    let mut intervals: BTreeMap<String, [Value; 2]> = BTreeMap::new();
    for (keys, value) in fields.rows("weather") {
        let ([starts, part], value) = (keys.as_slice(), text(value)) else {
            return Err(broken("weather"));
        };
        let interval = intervals.entry(starts.clone()).or_insert([Value::Null, Value::Null]);
        match part.as_str() {
            "ends" => interval[0] = value,
            "condition" => interval[1] = value,
            _ => return Err(broken("weather")),
        }
    }
    for (starts, [ends, condition]) in intervals {
        tx.run(ADD_WEATHER, &[org(who), text(id), text(&starts), ends, condition])?;
    }
    Ok(())
}

fn int(value: &str) -> Result<Value, Fail> {
    value.parse().map(Value::Int).map_err(|_| broken(value))
}

fn broken(field: &str) -> Fail {
    Fail::Store(format!("a kept version holds a field that is not a report's: {field}"))
}

pub(crate) fn mount() -> Mount {
    Mount::new("/daily-reports", "daily_reports")
        .operation(&VERSIONS, Reach::Org)
        .operation(&DIFF, Reach::Org)
        .operation(&ROLLBACK, Reach::Org)
}
