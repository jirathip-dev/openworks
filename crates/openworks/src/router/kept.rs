use openworks_core::{Call, Fail, Fields, Id, Record, Tx, Value, Version, Who};
use openworks_db::versions::{GET, KEEP, LATEST, LIST};

pub(crate) struct Kept {
    pub record: &'static str,
    pub bump: &'static str,
    pub snapshot: &'static str,
    pub steps: &'static [&'static str],
    pub restore: fn(&Call, &mut dyn Tx, &str, &Fields) -> Result<(), Fail>,
}

#[derive(Clone, Copy)]
pub(crate) enum Basis {
    New,
    Edit(i64),
    Step,
}

type Work<'a> = &'a mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>;

impl Kept {
    pub(crate) fn keep(&self, call: &Call, tx: &mut dyn Tx, id: &str, basis: Basis, work: Work) -> Result<i64, Fail> {
        self.kept(call, tx, id, basis, Value::Null, work)
    }

    pub(crate) fn list(&self, who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Vec<Record>, Fail> {
        let rows = tx.run(LIST, &[org(who), text(self.record), text(id)])?;
        rows.into_iter()
            .map(|row| match <[Value; 6]>::try_from(row) {
                Ok([Value::Text(key), number, by, at, operation, restores]) => Ok(Record {
                    id: Id(key),
                    fields: vec![
                        ("number", number),
                        ("by", by),
                        ("at", at),
                        ("operation", operation),
                        ("restores", restores),
                    ],
                }),
                _ => Err(Fail::Store("a version row is not a version".to_owned())),
            })
            .collect()
    }

    pub(crate) fn diff(
        &self,
        who: &Who,
        tx: &mut dyn Tx,
        id: &str,
        from: Option<i64>,
        to: i64,
    ) -> Result<Vec<Record>, Fail> {
        let old = match from {
            Some(from) => self.version(who, tx, id, from)?,
            None => Fields::default(),
        };
        let new = self.version(who, tx, id, to)?;
        let changed = openworks_core::diff(&old, &new).into_iter().map(|changed| {
            let step = self
                .steps
                .contains(&changed.field.split('/').next().unwrap_or_default());
            Record {
                id: Id(changed.field),
                fields: vec![
                    ("old", changed.old.map_or(Value::Null, Value::Text)),
                    ("new", changed.new.map_or(Value::Null, Value::Text)),
                    ("step", Value::Int(step.into())),
                ],
            }
        });
        Ok(changed.collect())
    }

    pub(crate) fn rollback(&self, call: &Call, tx: &mut dyn Tx, id: &str, read: i64, to: i64) -> Result<String, Fail> {
        let entered = self.version(call.who, tx, id, to)?.without(self.steps);
        let restore = self.restore;
        self.kept(call, tx, id, Basis::Edit(read), Value::Int(to), &mut |tx| {
            restore(call, tx, id, &entered)
        })?;
        Ok(id.to_owned())
    }

    fn kept(
        &self,
        call: &Call,
        tx: &mut dyn Tx,
        id: &str,
        basis: Basis,
        restores: Value,
        work: Work,
    ) -> Result<i64, Fail> {
        let (number, prior) = if let Basis::New = basis {
            work(tx)?;
            (1, Fields::default())
        } else {
            let number = match tx
                .run(self.bump, &[org(call.who), text(id)])?
                .first()
                .and_then(|row| row.first())
            {
                Some(Value::Int(number)) => *number,
                _ => return Err(Fail::NotFound),
            };
            if let Basis::Edit(read) = basis
                && read + 1 != number
            {
                return Err(Fail::Stale(number - 1));
            }
            let prior = self.prior(call.who, tx, id, number - 1)?;
            work(tx)?;
            (number, prior)
        };
        let fields = self.snapshot(call.who, tx, id)?;
        let kept = [
            org(call.who),
            text(self.record),
            text(id),
            Value::Int(number),
            text(&call.who.person.0),
            text(call.operation),
            Value::Int(call.at),
            restores,
            text(&fields.to_string()),
        ];
        tx.run(KEEP, &kept)?;
        (call.kept)(Version {
            record: self.record,
            id: Id(id.to_owned()),
            number,
            prior,
            fields,
        });
        Ok(number)
    }

    fn prior(&self, who: &Who, tx: &mut dyn Tx, id: &str, number: i64) -> Result<Fields, Fail> {
        let latest = tx.run(LATEST, &[org(who), text(self.record), text(id)])?;
        if let Some(row) = latest.first() {
            return document(row.get(1));
        }
        let found = self.snapshot(who, tx, id)?;
        let baseline = [
            org(who),
            text(self.record),
            text(id),
            Value::Int(number),
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            text(&found.to_string()),
        ];
        tx.run(KEEP, &baseline)?;
        Ok(found)
    }

    fn version(&self, who: &Who, tx: &mut dyn Tx, id: &str, number: i64) -> Result<Fields, Fail> {
        let rows = tx.run(GET, &[org(who), text(self.record), text(id), Value::Int(number)])?;
        document(rows.first().ok_or(Fail::NotFound)?.first())
    }

    fn snapshot(&self, who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Fields, Fail> {
        let mut fields = Fields::default();
        for row in tx.run(self.snapshot, &[org(who), text(id)])? {
            let mut parts: Vec<&str> = row
                .iter()
                .filter_map(|value| match value {
                    Value::Text(part) => Some(part.as_str()),
                    _ => None,
                })
                .collect();
            let value = match row.last() {
                Some(Value::Text(_)) => parts.pop().unwrap_or_default(),
                _ => continue,
            };
            fields.set(&parts, value);
        }
        Ok(fields)
    }
}

pub(crate) fn read(line: &str) -> Result<(&str, i64), Fail> {
    let invalid = || {
        Fail::Invalid(format!(
            "an edit names the version it read, as id, a tab and the version: {line}"
        ))
    };
    let (id, version) = line.trim().split_once('\t').ok_or_else(invalid)?;
    let version = version.trim().parse().map_err(|_| invalid())?;
    Ok((id.trim(), version))
}

pub(crate) fn number(line: &str) -> Result<i64, Fail> {
    line.trim()
        .parse()
        .ok()
        .filter(|number| *number > 0)
        .ok_or_else(|| Fail::Invalid(format!("not a version number: {line}")))
}

fn document(value: Option<&Value>) -> Result<Fields, Fail> {
    match value {
        Some(Value::Text(document)) => Fields::parse(document),
        _ => None,
    }
    .ok_or_else(|| Fail::Store("a kept version holds no fields".to_owned()))
}

fn org(who: &Who) -> Value {
    Value::Text(who.org.0.clone())
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}
