use openworks_core::{Call, Date, Declaration, Fail, Id, Letterhead, Mount, Reach, Record, Tx, Value, Who};
use openworks_db::attachments::FIND;
use openworks_db::orgs::{
    LETTERHEAD as LETTERHEAD_SQL, LIST as LIST_SQL, RENAME as RENAME_SQL, SET_LETTERHEAD, SET_UTC_OFFSET,
};

use crate::UtcOffset;

/// Lists the caller's orgs as records of kind `orgs`.
pub const LIST: Declaration = openworks_core::list!("list", needs: Read, record: "orgs", queries: [LIST_SQL], list);

/// Renames the caller's org to the body.
pub const RENAME: Declaration = openworks_core::write!("rename", needs: Settings, queries: [RENAME_SQL], rename);

/// Sets the caller's org's time zone to the body's offset from UTC, such as `+07:00`; number series take their period in it.
pub const ZONE: Declaration = openworks_core::write!("zone", needs: Settings, queries: [SET_UTC_OFFSET], zone);

/// Sets the letterhead heading every PDF of the caller's org from its image file (an empty line for none), company name and address lines; an empty body clears it, and the org's name heads them again.
pub const LETTERHEAD: Declaration = openworks_core::write!(
    "letterhead",
    needs: Settings,
    queries: [FIND, SET_LETTERHEAD],
    set_letterhead,
);

fn list(who: &Who, tx: &mut dyn Tx, _: &str) -> Result<Vec<Record>, Fail> {
    let rows = tx.run(LIST_SQL, &[Value::Text(who.org.0.clone())])?;
    rows.into_iter()
        .map(|row| match <[Value; 2]>::try_from(row) {
            Ok([Value::Text(id), name]) => Ok(Record {
                id: Id(id),
                fields: vec![("name", name)],
            }),
            _ => Err(Fail::Store("an org row is its id and name".to_owned())),
        })
        .collect()
}

fn rename(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let name = call.body.trim();
    if name.is_empty() {
        return Err(Fail::Invalid("an org needs a name".to_owned()));
    }
    tx.run(
        RENAME_SQL,
        &[Value::Text(call.who.org.0.clone()), Value::Text(name.to_owned())],
    )?;
    Ok(name.to_owned())
}

fn zone(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let offset = UtcOffset::parse(call.body.trim())?;
    tx.run(
        SET_UTC_OFFSET,
        &[Value::Text(call.who.org.0.clone()), Value::Int(offset.minutes())],
    )?;
    Ok(offset.to_string())
}

pub(crate) fn today(call: &Call, tx: &mut dyn Tx) -> Result<(Date, UtcOffset), Fail> {
    let offset = UtcOffset::of_org(call, tx)?;
    let day = Date::on(call.at, offset.minutes())
        .ok_or_else(|| Fail::Invalid("the time is past the year 9999".to_owned()))?;
    Ok((day, offset))
}

fn set_letterhead(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let mut lines = call.body.lines().map(str::trim);
    let (image, name) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
    let address: Vec<String> = lines.filter(|line| !line.is_empty()).map(str::to_owned).collect();
    let set = |text: &str| {
        if text.is_empty() {
            Value::Null
        } else {
            Value::Text(text.to_owned())
        }
    };
    if name.is_empty() && !(image.is_empty() && address.is_empty()) {
        return Err(Fail::Invalid("a letterhead needs the company's name".to_owned()));
    }
    if !image.is_empty() {
        if tx.run(FIND, &[org(call), Value::Text(image.to_owned())])?.is_empty() {
            return Err(Fail::Invalid(format!("no file {image}")));
        }
        let letterhead = Letterhead {
            image: Some(file(call, image)?),
            name: name.to_owned(),
            address: address.clone(),
        };
        openworks_core::pdf("", "{}", &[], &letterhead)?;
    }
    tx.run(
        SET_LETTERHEAD,
        &[org(call), set(image), set(name), set(&address.join("\n"))],
    )?;
    Ok(name.to_owned())
}

pub(crate) fn pdf(
    call: &Call,
    tx: &mut dyn Tx,
    template: &str,
    data: &serde_json::Value,
    files: &[(String, Vec<u8>)],
) -> Result<Vec<u8>, Fail> {
    let row = tx
        .run(LETTERHEAD_SQL, &[org(call)])?
        .into_iter()
        .next()
        .ok_or(Fail::NotFound)?;
    let letterhead = match <[Value; 4]>::try_from(row) {
        Ok([Value::Text(org_name), _, Value::Null, _]) => Letterhead {
            image: None,
            name: org_name,
            address: Vec::new(),
        },
        Ok([_, image, Value::Text(name), address]) => Letterhead {
            image: match image {
                Value::Text(image) => Some(file(call, &image)?),
                _ => None,
            },
            name,
            address: match address {
                Value::Text(address) => address.lines().map(str::to_owned).collect(),
                _ => Vec::new(),
            },
        },
        _ => {
            return Err(Fail::Store(
                "a letterhead row is the org's name, image, company name and address".to_owned(),
            ));
        }
    };
    openworks_core::pdf(template, &data.to_string(), files, &letterhead)
}

fn org(call: &Call) -> Value {
    Value::Text(call.who.org.0.clone())
}

fn file(call: &Call, id: &str) -> Result<Vec<u8>, Fail> {
    call.files
        .get(&format!("{}/{id}", call.who.org.0))?
        .ok_or_else(|| Fail::Store(format!("file {id} is not in the host's files")))
}

pub(crate) fn mount() -> Mount {
    Mount::new("/orgs", "orgs")
        .operation(&LIST, Reach::Org)
        .operation(&RENAME, Reach::Org)
        .operation(&ZONE, Reach::Org)
        .operation(&LETTERHEAD, Reach::Org)
}
