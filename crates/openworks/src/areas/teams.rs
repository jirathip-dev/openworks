use openworks_core::{Call, Declaration, Fail, Mount, Reach, Record, Right, Tx, Who};
use openworks_db::teams::{ADD, LIST as LIST_SQL, RESTORE as RESTORE_SQL, RETIRE as RETIRE_SQL, SAVE as SAVE_SQL};

use crate::clients::{changed, lines, named, org, retired, stamp, unstamp};
use crate::projects::{records, text};

/// Lists the org's teams, the retired ones when the body is `yes`, as records of kind `teams`.
pub const LIST: Declaration = openworks_core::list!("list", needs: Read, record: "teams", queries: [LIST_SQL], list);

/// Saves a team from a body of `id` and `name` lines; an empty id adds one; answers its id.
pub const SAVE: Declaration = openworks_core::create!("save", right: Right::Plan, queries: [ADD, SAVE_SQL], save);

/// Retires the team with the body's id: no list shows it unless asked for the retired ones.
pub const RETIRE: Declaration = openworks_core::write!("retire", needs: Settings, queries: [RETIRE_SQL], retire);

/// Restores the retired team with the body's id.
pub const RESTORE: Declaration = openworks_core::write!("restore", needs: Settings, queries: [RESTORE_SQL], restore);

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    records(tx.run(LIST_SQL, &[org(who), retired(body)?])?, &["name"])
}

fn retire(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    stamp(call, tx, RETIRE_SQL)
}

fn restore(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    unstamp(call, tx, RESTORE_SQL)
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, name] = lines(call.body)?;
    let name = named(name)?;
    if id.is_empty() {
        let id = (call.fresh)().0;
        tx.run(ADD, &[org(call.who), text(&id), name])?;
        return Ok(id);
    }
    changed(tx.run(SAVE_SQL, &[org(call.who), text(id), name])?)
}

pub(crate) fn mount() -> Mount {
    Mount::new("/teams", "teams")
        .operation(&LIST, Reach::Org)
        .operation(&SAVE, Reach::Org)
        .operation(&RETIRE, Reach::Org)
        .operation(&RESTORE, Reach::Org)
}
