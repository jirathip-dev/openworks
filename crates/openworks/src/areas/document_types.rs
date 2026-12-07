use openworks_core::{Call, Declaration, Fail, Mount, Reach, Record, Right, Tx, Value, Who};
use openworks_db::document_types::{
    LIST as TYPES_SQL, RESTORE as TYPE_RESTORE_SQL, RETIRE as TYPE_RETIRE_SQL, SAVE as TYPE_SAVE_SQL,
};

use crate::clients::{lines, named, org, stamp, unstamp};
use crate::projects::{records, text};
use crate::tasks::count;

/// Lists the company's document types by sort, retired ones included, as records of kind `document_types`.
pub const TYPES: Declaration =
    openworks_core::list!("types", needs: Read, record: "document_types", queries: [TYPES_SQL], types);

/// Adds a document type from `key`, `name` and `sort` lines, or renames and resorts the one with that key; answers the key.
pub const TYPE_SAVE: Declaration =
    openworks_core::write!("type-save", right: Right::Documents, queries: [TYPE_SAVE_SQL], type_save);

/// Retires the document type with the body's key: documents already held keep it.
pub const TYPE_RETIRE: Declaration =
    openworks_core::write!("type-retire", right: Right::Documents, queries: [TYPE_RETIRE_SQL], type_retire);

/// Restores the retired document type with the body's key.
pub const TYPE_RESTORE: Declaration =
    openworks_core::write!("type-restore", right: Right::Documents, queries: [TYPE_RESTORE_SQL], type_restore);

fn types(who: &Who, tx: &mut dyn Tx, _: &str) -> Result<Vec<Record>, Fail> {
    records(tx.run(TYPES_SQL, &[org(who)])?, &["name", "sort", "retired_at"])
}

fn type_save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [key, name, sort] = lines(call.body)?;
    if key.is_empty() {
        return Err(Fail::Invalid("a document type needs a key".to_owned()));
    }
    let sort = Value::Int(count("sort", sort)?);
    tx.run(TYPE_SAVE_SQL, &[org(call.who), text(key), named(name)?, sort])?;
    Ok(key.to_owned())
}

fn type_retire(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    stamp(call, tx, TYPE_RETIRE_SQL)
}

fn type_restore(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    unstamp(call, tx, TYPE_RESTORE_SQL)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/documents", "documents")
        .operation(&TYPES, Reach::Org)
        .operation(&TYPE_SAVE, Reach::Org)
        .operation(&TYPE_RETIRE, Reach::Org)
        .operation(&TYPE_RESTORE, Reach::Org)
}
