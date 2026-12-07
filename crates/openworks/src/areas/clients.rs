use openworks_core::{Call, Declaration, Fail, Id, Mount, Reach, Record, Right, Row, Tx, Value, Who};
use openworks_db::clients::{
    ADD, GET as GET_SQL, LIST as LIST_SQL, RESTORE as RESTORE_SQL, RETIRE as RETIRE_SQL, SAVE as SAVE_SQL,
    SYNC as SYNC_SQL,
};

use crate::{Host, Openworks};

/// Lists the org's clients, the retired ones when the body is `yes`, as records of kind `clients`.
pub const LIST: Declaration = openworks_core::list!("list", needs: Read, record: "clients", queries: [LIST_SQL], list);

/// Reads the client with the body's id, as a page of one record of kind `clients`.
pub const GET: Declaration = openworks_core::list!("get", needs: Read, record: "clients", queries: [GET_SQL], get);

/// Saves a client from a body of `id`, `name` and `host_ref` lines; an empty id adds one; answers its id.
pub const SAVE: Declaration = openworks_core::create!("save", right: Right::Plan, queries: [ADD, SAVE_SQL], save);

/// Retires the client with the body's id: no list shows it unless asked for the retired ones.
pub const RETIRE: Declaration = openworks_core::write!("retire", needs: Settings, queries: [RETIRE_SQL], retire);

/// Restores the retired client with the body's id.
pub const RESTORE: Declaration = openworks_core::write!("restore", needs: Settings, queries: [RESTORE_SQL], restore);

/// Adds or renames the client a host knows by reference, from a body of `host_ref` and `name` lines; answers its id.
pub const SYNC: Declaration = openworks_core::write!("sync", right: Right::Plan, queries: [SYNC_SQL], sync);

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let rows = tx.run(LIST_SQL, &[org(who), retired(body)?])?;
    rows.into_iter().map(record).collect()
}

fn get(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let rows = tx.run(GET_SQL, &[org(who), Value::Text(body.trim().to_owned())])?;
    found(rows.into_iter().map(record).collect::<Result<_, _>>()?)
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, name, host_ref] = lines(call.body)?;
    let (name, host_ref) = (named(name)?, optional(host_ref));
    if id.is_empty() {
        let id = (call.fresh)().0;
        tx.run(ADD, &[org(call.who), Value::Text(id.clone()), name, host_ref])?;
        return Ok(id);
    }
    changed(tx.run(SAVE_SQL, &[org(call.who), Value::Text(id.to_owned()), name, host_ref])?)
}

fn retire(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    stamp(call, tx, RETIRE_SQL)
}

fn restore(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    unstamp(call, tx, RESTORE_SQL)
}

fn sync(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [host_ref, name] = lines(call.body)?;
    if host_ref.is_empty() {
        return Err(Fail::Invalid("a synced client needs a host_ref".to_owned()));
    }
    let params = [
        org(call.who),
        Value::Text((call.fresh)().0),
        named(name)?,
        Value::Text(host_ref.to_owned()),
    ];
    changed(tx.run(SYNC_SQL, &params)?)
}

fn record(row: Row) -> Result<Record, Fail> {
    match <[Value; 4]>::try_from(row) {
        Ok([Value::Text(id), name, host_ref, deactivated_at]) => Ok(Record {
            id: Id(id),
            fields: vec![
                ("name", name),
                ("host_ref", host_ref),
                ("deactivated_at", deactivated_at),
            ],
        }),
        _ => Err(Fail::Store(
            "a client row is its id, name, host_ref and deactivated_at".to_owned(),
        )),
    }
}

pub(crate) fn lines<const N: usize>(body: &str) -> Result<[&str; N], Fail> {
    let lines: Vec<&str> = body.split('\n').map(str::trim).collect();
    if lines.len() > N {
        return Err(Fail::Invalid(format!("expected at most {N} lines")));
    }
    Ok(std::array::from_fn(|at| lines.get(at).copied().unwrap_or("")))
}

pub(crate) fn named(name: &str) -> Result<Value, Fail> {
    if name.is_empty() {
        Err(Fail::Invalid("a name is needed".to_owned()))
    } else {
        Ok(Value::Text(name.to_owned()))
    }
}

pub(crate) fn optional(text: &str) -> Value {
    if text.is_empty() {
        Value::Null
    } else {
        Value::Text(text.to_owned())
    }
}

pub(crate) fn found(records: Vec<Record>) -> Result<Vec<Record>, Fail> {
    if records.is_empty() {
        Err(Fail::NotFound)
    } else {
        Ok(records)
    }
}

pub(crate) fn changed(rows: Vec<Row>) -> Result<String, Fail> {
    match rows.into_iter().next().and_then(|row| row.into_iter().next()) {
        Some(Value::Text(id)) => Ok(id),
        _ => Err(Fail::NotFound),
    }
}

pub(crate) fn retired(body: &str) -> Result<Value, Fail> {
    match body.trim() {
        "" | "no" => Ok(Value::Int(0)),
        "yes" => Ok(Value::Int(1)),
        _ => Err(Fail::Invalid("retired is yes or no".to_owned())),
    }
}

pub(crate) fn stamp(call: &Call, tx: &mut dyn Tx, sql: &'static str) -> Result<String, Fail> {
    changed(tx.run(sql, &[org(call.who), text(call.body), Value::Int(call.at)])?)
}

pub(crate) fn unstamp(call: &Call, tx: &mut dyn Tx, sql: &'static str) -> Result<String, Fail> {
    changed(tx.run(sql, &[org(call.who), text(call.body)])?)
}

fn text(body: &str) -> Value {
    Value::Text(body.trim().to_owned())
}

pub(crate) fn org(who: &Who) -> Value {
    Value::Text(who.org.0.clone())
}

pub(crate) fn mount() -> Mount {
    Mount::new("/clients", "clients")
        .operation(&LIST, Reach::Org)
        .operation(&GET, Reach::Org)
        .operation(&SAVE, Reach::Org)
        .operation(&RETIRE, Reach::Org)
        .operation(&RESTORE, Reach::Org)
        .operation(&SYNC, Reach::Org)
}

impl<H: Host> Openworks<H> {
    /// Adds the client the host knows by `host_ref`, or renames it, on the host's word; answers the client's id.
    pub fn sync_client(&self, by: Id, org: Id, host_ref: &str, name: &str) -> Result<String, Fail> {
        self.as_host(by, org, &SYNC, "clients", &format!("{host_ref}\n{name}"))
    }
}
