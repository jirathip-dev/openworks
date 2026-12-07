use openworks_core::{Call, Declaration, Fail, Mount, Reach, Right, Tx};
use openworks_db::rights::{GIVE_MEMBER, GIVE_TEAM, HELD as HELD_SQL, MEMBER, TAKE_MEMBER, TAKE_TEAM};
use openworks_db::teams::GET as TEAM;

use crate::clients::org;
use crate::projects::{plain, text};
use crate::router::address;

/// Answers the caller's role, then each right they hold, a key a line.
pub const MINE: Declaration = openworks_core::closed!("mine", needs: Read, |who, _| {
    let keys = who.rights.iter().map(Right::key);
    Ok([who.role.name()].into_iter().chain(keys).collect::<Vec<_>>().join("\n"))
});

/// Lists every declared right, a key a line.
pub const LIST: Declaration = openworks_core::read!("list", needs: Read, queries: [], |call, _| {
    Ok(call.rights.iter().map(|right| right.key()).collect::<Vec<_>>().join("\n"))
});

/// Lists every given right, a `team <team id> <right>` or `person <email> <right>` line each.
pub const HELD: Declaration = openworks_core::read!("held", needs: Members, queries: [HELD_SQL], held);

/// Gives a right from a body of `team <team id> <right>` or `person <email> <right>`; answers the same line.
pub const GIVE: Declaration =
    openworks_core::write!("give", needs: Members, queries: [TEAM, MEMBER, GIVE_TEAM, GIVE_MEMBER], give);

/// Takes a right from a body of `team <team id> <right>` or `person <email> <right>`; answers the same line.
pub const TAKE: Declaration = openworks_core::write!("take", needs: Members, queries: [TAKE_TEAM, TAKE_MEMBER], take);

enum Holder {
    Team(String),
    Person(String),
}

fn held(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let rows = tx.run(HELD_SQL, &[org(call.who)])?;
    let lines: Vec<String> = rows
        .iter()
        .map(|row| format!("{} {} {}", plain(row.first()), plain(row.get(1)), plain(row.get(2))))
        .collect();
    Ok(lines.join("\n"))
}

fn give(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let (holder, right) = grant(call)?;
    if !call.rights.iter().any(|declared| declared.key() == right) {
        return Err(Fail::Invalid(format!("no right {right}")));
    }
    let params = |key: &str| [org(call.who), text(key), text(right)];
    match &holder {
        Holder::Team(team) if tx.run(TEAM, &[org(call.who), text(team)])?.is_empty() => Err(Fail::NotFound),
        Holder::Person(email) if tx.run(MEMBER, &[org(call.who), text(email)])?.is_empty() => {
            Err(Fail::Invalid(format!("{email} is no member")))
        }
        Holder::Team(team) => tx.run(GIVE_TEAM, &params(team)).map(drop),
        Holder::Person(email) => tx.run(GIVE_MEMBER, &params(email)).map(drop),
    }?;
    Ok(line(&holder, right))
}

fn take(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let (holder, right) = grant(call)?;
    let params = |key: &str| [org(call.who), text(key), text(right)];
    match &holder {
        Holder::Team(team) => tx.run(TAKE_TEAM, &params(team))?,
        Holder::Person(email) => tx.run(TAKE_MEMBER, &params(email))?,
    };
    Ok(line(&holder, right))
}

fn grant<'a>(call: &'a Call) -> Result<(Holder, &'a str), Fail> {
    match call.body.split_whitespace().collect::<Vec<_>>()[..] {
        ["team", team, right] => Ok((Holder::Team(team.to_owned()), right)),
        ["person", email, right] => Ok((Holder::Person(address(email)?), right)),
        _ => Err(Fail::Invalid(
            "a grant is `team <team id> <right>` or `person <email> <right>`".to_owned(),
        )),
    }
}

fn line(holder: &Holder, right: &str) -> String {
    match holder {
        Holder::Team(team) => format!("team {team} {right}"),
        Holder::Person(email) => format!("person {email} {right}"),
    }
}

pub(crate) fn mount() -> Mount {
    Mount::new("/rights", "rights")
        .operation(&MINE, Reach::Org)
        .operation(&LIST, Reach::Org)
        .operation(&HELD, Reach::Org)
        .operation(&GIVE, Reach::Org)
        .operation(&TAKE, Reach::Org)
}
