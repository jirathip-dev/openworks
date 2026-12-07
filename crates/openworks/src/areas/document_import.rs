use std::collections::{BTreeMap, HashMap, HashSet};

use openworks_core::{Call, Declaration, Fail, Mount, Reach, Right, Tx, Value};
use openworks_db::attachments::FIND;
use openworks_db::document_types::GET as TYPE;
use openworks_db::worker_documents::{HOLDS, IMPORT as IMPORT_SQL, SOURCE};
use openworks_db::workers;

use crate::clients::org;
use crate::documents::dated;
use crate::projects::{plain, text};

/// Copies worker documents from `source worker type file number issued_on expires_on added_at replaces` tab-separated lines, the file a stored file's id or an http(s) link and an earlier version on a line before the one that replaces it; a source copied already adds nothing; answers a `type<TAB>added N<TAB>already N` line each, and refuses with every line it could not map.
pub const IMPORT: Declaration = openworks_core::write!(
    "import",
    right: Right::Documents,
    queries: [SOURCE, workers::GET, TYPE, FIND, HOLDS, IMPORT_SQL],
    import,
);

/// Reads what an import of the same body would add, writing nothing: a `type<TAB>added N<TAB>already N` line each, then a `line N<TAB>source<TAB>why` line for each line it could not map.
pub const CHECK: Declaration = openworks_core::read!(
    "import-check",
    right: Right::Documents,
    queries: [SOURCE, workers::GET, TYPE, FIND, HOLDS],
    check,
);

const SHAPE: &str =
    "an import line is source, worker, type, file, number, issued_on, expires_on, added_at and replaces";

struct Known {
    id: String,
    worker: String,
    key: String,
    replaced: bool,
}

#[derive(Default)]
struct Plan {
    known: HashMap<String, Known>,
    seen: HashSet<String>,
    roots: HashSet<(String, String)>,
    counts: BTreeMap<String, [usize; 2]>,
    unmapped: Vec<String>,
    rows: Vec<Vec<Value>>,
}

fn import(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let plan = Plan::of(call, tx)?;
    if !plan.unmapped.is_empty() {
        return Err(Fail::Invalid(plan.report()));
    }
    for row in &plan.rows {
        tx.run(IMPORT_SQL, row)?;
    }
    Ok(plan.report())
}

fn check(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    Ok(Plan::of(call, tx)?.report())
}

fn invalid<T>(why: String) -> Result<T, Fail> {
    Err(Fail::Invalid(why))
}

fn fields(line: &str) -> Result<[&str; 9], Fail> {
    let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
    match <[&str; 9]>::try_from(fields) {
        Ok(fields) if !fields[0].is_empty() => Ok(fields),
        _ => invalid(SHAPE.to_owned()),
    }
}

fn millis(at: &str, now: i64) -> Result<i64, Fail> {
    match at {
        "" => Ok(now),
        at => at
            .parse()
            .or_else(|_| invalid(format!("added_at is not a time in milliseconds: {at}"))),
    }
}

fn optional(value: Option<String>) -> Value {
    value
        .filter(|value| !value.is_empty())
        .map_or(Value::Null, |value| text(&value))
}

impl Plan {
    fn of(call: &Call, tx: &mut dyn Tx) -> Result<Self, Fail> {
        let mut plan = Self::default();
        for (at, line) in call.body.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            match plan.map(call, tx, line) {
                Ok(()) => {}
                Err(Fail::Invalid(why)) => {
                    let source = line.split('\t').next().unwrap_or_default().trim();
                    plan.unmapped.push(format!("line {}\t{source}\t{why}", at + 1));
                }
                Err(fail) => return Err(fail),
            }
        }
        Ok(plan)
    }

    fn report(&self) -> String {
        let counts =
            (self.counts.iter()).map(|(key, [added, already])| format!("{key}\tadded {added}\talready {already}"));
        counts
            .chain(self.unmapped.iter().cloned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn known(&mut self, call: &Call, tx: &mut dyn Tx, source: &str) -> Result<Option<&mut Known>, Fail> {
        if !self.known.contains_key(source)
            && let Some(row) = tx.run(SOURCE, &[org(call.who), text(source)])?.into_iter().next()
        {
            let known = Known {
                id: plain(row.first()),
                worker: plain(row.get(1)),
                key: plain(row.get(2)),
                replaced: row.get(3) != Some(&Value::Int(0)),
            };
            self.known.insert(source.to_owned(), known);
        }
        Ok(self.known.get_mut(source))
    }

    fn map(&mut self, call: &Call, tx: &mut dyn Tx, line: &str) -> Result<(), Fail> {
        let [
            source,
            worker,
            key,
            file,
            number,
            issued_on,
            expires_on,
            added_at,
            replaces,
        ] = fields(line)?;
        if !self.seen.insert(source.to_owned()) {
            return invalid(format!("source {source} is on an earlier line"));
        }
        if let Some(known) = self.known(call, tx, source)? {
            let key = known.key.clone();
            self.counts.entry(key).or_default()[1] += 1;
            return Ok(());
        }
        let who = org(call.who);
        if tx.run(workers::GET, &[who.clone(), text(worker)])?.is_empty() {
            return invalid(format!("no worker {worker}"));
        }
        if tx.run(TYPE, &[who.clone(), text(key)])?.is_empty() {
            return invalid(format!("no document type {key}"));
        }
        let (expires_on, issued_on) = dated(expires_on, issued_on)?;
        let (attachment, linked) = self.file(tx, &who, file)?;
        let added_at = millis(added_at, call.at)?;
        let replaces = self.replaces(call, tx, source, (worker, key), replaces)?;
        let id = (call.fresh)().0;
        self.rows.push(vec![
            who,
            text(&id),
            text(worker),
            text(key),
            attachment,
            optional(expires_on.map(|day| day.to_string())),
            replaces,
            text(&call.who.person.0),
            Value::Int(added_at),
            optional(Some(number.to_owned())),
            optional(issued_on.map(|day| day.to_string())),
            linked,
            text(source),
        ]);
        let (worker, key) = (worker.to_owned(), key.to_owned());
        self.counts.entry(key.clone()).or_default()[0] += 1;
        let known = Known {
            id,
            worker,
            key,
            replaced: false,
        };
        self.known.insert(source.to_owned(), known);
        Ok(())
    }

    fn file(&self, tx: &mut dyn Tx, who: &Value, file: &str) -> Result<(Value, Value), Fail> {
        if file.starts_with("https://") || file.starts_with("http://") {
            return Ok((Value::Null, text(file)));
        }
        if file.is_empty() || tx.run(FIND, &[who.clone(), text(file)])?.is_empty() {
            return invalid(format!("no stored file or http(s) link {file}"));
        }
        if self.rows.iter().any(|row| row.get(4) == Some(&text(file))) {
            return invalid(format!("stored file {file} is on an earlier line"));
        }
        Ok((text(file), Value::Null))
    }

    fn replaces(
        &mut self,
        call: &Call,
        tx: &mut dyn Tx,
        source: &str,
        (worker, key): (&str, &str),
        replaces: &str,
    ) -> Result<Value, Fail> {
        if replaces.is_empty() {
            let held = !tx.run(HOLDS, &[org(call.who), text(worker), text(key)])?.is_empty();
            if held || !self.roots.insert((worker.to_owned(), key.to_owned())) {
                return invalid(format!(
                    "worker {worker} holds a {key} document already: {source} must name the one it replaces"
                ));
            }
            return Ok(Value::Null);
        }
        let Some(old) = self.known(call, tx, replaces)? else {
            return invalid(format!("no source {replaces} on an earlier line or copied before"));
        };
        if (old.worker.as_str(), old.key.as_str()) != (worker, key) {
            return invalid(format!("source {replaces} is another worker's or type's document"));
        }
        if old.replaced {
            return invalid(format!("source {replaces} is replaced already"));
        }
        old.replaced = true;
        Ok(text(&old.id))
    }
}

pub(crate) fn mount() -> Mount {
    Mount::new("/documents", "documents")
        .operation(&IMPORT, Reach::Org)
        .operation(&CHECK, Reach::Org)
}
