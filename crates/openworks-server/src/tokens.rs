use openworks::{Caller, Via};
use openworks_core::{Fail, Id, Tx, Value};
use sha2::{Digest, Sha256};

use crate::store::{hex, random, via};

const FIND: &str = "select org_id, person_id, email, via, created_at from server.tokens where token_hash = $1";

const LIFETIME_MS: i64 = 30 * 24 * 60 * 60 * 1000;

const SAVE: &str =
    "insert into server.tokens (token_hash, org_id, person_id, email, via, created_at) values ($1, $2, $3, $4, $5, $6)";

const SWEEP: &str = "delete from server.tokens where created_at <= $1";

const DROP: &str = "delete from server.tokens where token_hash = $1 and org_id = $2 returning org_id";

const DROP_PERSON: &str = "delete from server.tokens where person_id = $1 and via = 'person' returning org_id";

pub(crate) fn find(tx: &mut dyn Tx, token: &str, now: i64) -> Result<Option<Caller>, Fail> {
    let rows = tx.run(FIND, &[Value::Text(hashed(token))])?;
    Ok(match rows.into_iter().next().as_deref() {
        Some(
            [
                Value::Text(org),
                Value::Text(person),
                Value::Text(email),
                Value::Text(via),
                Value::Int(created_at),
            ],
        ) if now - created_at < LIFETIME_MS => Some(Caller {
            person: Id(person.clone()),
            email: email.clone(),
            org: Id(org.clone()),
            via: if via == "assistant" {
                Via::Assistant
            } else {
                Via::Person
            },
        }),
        _ => None,
    })
}

pub(crate) fn issue(tx: &mut dyn Tx, caller: &Caller, at: i64) -> Result<String, Fail> {
    tx.run(SWEEP, &[Value::Int(at - LIFETIME_MS)])?;
    let token = hex(&random::<32>()?);
    tx.run(
        SAVE,
        &[
            Value::Text(hashed(&token)),
            Value::Text(caller.org.0.clone()),
            Value::Text(caller.person.0.clone()),
            Value::Text(caller.email.clone()),
            Value::Text(via(caller).to_owned()),
            Value::Int(at),
        ],
    )?;
    Ok(token)
}

pub(crate) fn revoke(tx: &mut dyn Tx, caller: &Caller, token: &str) -> Result<(), Fail> {
    let rows = match caller.via {
        Via::Person => tx.run(DROP_PERSON, &[Value::Text(caller.person.0.clone())])?,
        Via::Assistant => tx.run(DROP, &[Value::Text(hashed(token)), Value::Text(caller.org.0.clone())])?,
    };
    if rows.is_empty() { Err(Fail::NotFound) } else { Ok(()) }
}

fn hashed(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a failing test panics")]
mod tests {
    use std::env;

    use openworks::{Caller, Host, Via};
    use openworks_core::{Fail, Id, Tx, Value};

    use super::{LIFETIME_MS, find, issue};
    use crate::Store;

    const ORG: &str = "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)";

    const COUNT: &str = "select count(*) from server.tokens where org_id = $1";

    fn count(tx: &mut dyn Tx, org: &Id) -> Result<Value, Fail> {
        Ok(tx.run(COUNT, &[Value::Text(org.0.clone())])?.remove(0).remove(0))
    }

    #[test]
    fn issuing_a_token_deletes_expired_rows_and_a_token_stops_working_after_its_lifetime() {
        let Ok(url) = env::var("OPENWORKS_TEST_DATABASE_URL") else {
            return;
        };
        let store = Store::connect(&url, env::temp_dir().join("tokens-files")).unwrap();
        store.migrate().unwrap();
        let org = (&store).id();
        let caller = Caller {
            person: Id("p".to_owned()),
            email: "owner@o.test".to_owned(),
            org: org.clone(),
            via: Via::Person,
        };
        (&store)
            .transact(&mut |tx| {
                tx.run(ORG, &[Value::Text(org.0.clone())])?;
                let at = 1_000;
                let old = issue(tx, &caller, at)?;
                let kept = issue(tx, &caller, at + 1)?;
                assert_eq!(count(tx, &org)?, Value::Int(2));
                assert_eq!(
                    find(tx, &old, at + LIFETIME_MS - 1)?.map(|found| found.org),
                    Some(org.clone())
                );
                assert!(find(tx, &old, at + LIFETIME_MS)?.is_none());
                let fresh = issue(tx, &caller, at + LIFETIME_MS)?;
                assert_eq!(count(tx, &org)?, Value::Int(2));
                assert!(find(tx, &kept, at + LIFETIME_MS)?.is_some());
                assert!(find(tx, &fresh, at + LIFETIME_MS)?.is_some());
                Ok(())
            })
            .unwrap();
    }
}
