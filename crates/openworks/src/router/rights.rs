use std::collections::HashSet;

use openworks_core::{Approval, Fail, Mount, Needs, Right, Rights, Role, Tx, Value};

use crate::{Caller, Refused};

pub(crate) fn declared(rights: &[Right], mounts: &[Mount], approvals: &[Approval]) -> Result<(), Refused> {
    let mut keys = HashSet::new();
    if let Some(twice) = rights.iter().find(|right| !keys.insert(right.key())) {
        return Err(Refused::DuplicateRight(twice.key()));
    }
    let needed = mounts
        .iter()
        .flat_map(|mount| mount.operations().iter().map(|(declaration, _)| declaration.needs()))
        .chain(approvals.iter().map(|approval| Needs::Right(approval.needs)));
    for needs in needed {
        if let Needs::Right(right) = needs
            && !rights.contains(&right)
        {
            return Err(Refused::UndeclaredRight(right.key()));
        }
    }
    Ok(())
}

fn given(tx: &mut dyn Tx, caller: &Caller, role: Role) -> Result<Vec<String>, Fail> {
    if matches!(role, Role::Owner | Role::Viewer) {
        return Ok(Vec::new());
    }
    let params = [Value::Text(caller.org.0.clone()), Value::Text(caller.person.0.clone())];
    tx.run(openworks_db::rights::GIVEN, &params)?
        .into_iter()
        .map(|row| match row.as_slice() {
            [Value::Text(key)] => Ok(key.clone()),
            _ => Err(Fail::Store("a given right row is its key".to_owned())),
        })
        .collect()
}

pub(crate) fn member(
    tx: &mut dyn Tx,
    caller: &Caller,
    declared: &[Right],
    keeps: &dyn Fn(Right) -> bool,
) -> Result<(Role, Rights, bool), Fail> {
    let org = Value::Text(caller.org.0.clone());
    let person = Value::Text(caller.person.0.clone());
    let mut rows = tx.run(openworks_db::members::FIND, &[org.clone(), person.clone()])?;
    let tied = rows.is_empty();
    if tied {
        let email = crate::address(&caller.email).map_err(|_| Fail::NotMember)?;
        rows = tx.run(openworks_db::members::TIE, &[org, person, Value::Text(email)])?;
    }
    let role = match rows.first().map(Vec::as_slice) {
        None => return Err(Fail::NotMember),
        Some([Value::Text(role)]) => Role::named(role),
        Some(_) => None,
    };
    let role = role.ok_or_else(|| Fail::Store("a member row holds no role".to_owned()))?;
    let given = given(tx, caller, role)?;
    Ok((role, Rights::resolve(role, declared, &given, keeps), tied))
}
