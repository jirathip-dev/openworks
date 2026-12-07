#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod memory;
mod table;

use memory::{T0, ok, send};
use openworks::Openworks;
use openworks_core::{Fail, Id, Row, Tx, Value};
use openworks_db::{clients, sites};
use table::{Trail, change, select, text};

#[derive(Clone, Default)]
struct Store {
    clients: Vec<Row>,
    sites: Vec<Row>,
    trail: Trail,
}

fn deactivate(at: &Value) -> impl FnOnce(&mut Row) {
    move |row| {
        if let Some(last) = row.last_mut().filter(|last| **last == Value::Null) {
            *last = at.clone();
        }
    }
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        let keyed = |row: &Row| row[0] == p[0] && row[1] == p[1];
        let by_ref = |row: &Row| row[0] == p[0] && row[3] == p[3];
        if let Some(rows) = self.trail.run(sql, p) {
            return Ok(rows);
        }
        Ok(match sql {
            clients::LIST => {
                let retired = p[1] == Value::Int(1);
                let mut rows = select(&self.clients, |row| {
                    row[0] == p[0] && (row[4] != Value::Null) == retired
                });
                rows.sort_by_key(|row| format!("{:?}", row[1]));
                rows
            }
            clients::GET => select(&self.clients, keyed),
            clients::ADD => {
                if p[3] != Value::Null && self.clients.iter().any(by_ref) {
                    return Err(Fail::Store("host_ref taken".to_owned()));
                }
                self.clients.push([&p[..4], &[Value::Null]].concat());
                Vec::new()
            }
            clients::SYNC if !self.clients.iter().any(by_ref) => {
                self.clients.push([&p[..4], &[Value::Null]].concat());
                vec![vec![p[1].clone()]]
            }
            clients::SYNC => change(&mut self.clients, by_ref, |row| row[2] = p[2].clone()),
            clients::SAVE => change(&mut self.clients, keyed, |row| row[2..4].clone_from_slice(&p[2..4])),
            clients::RETIRE => change(&mut self.clients, keyed, deactivate(&p[2])),
            clients::RESTORE => change(&mut self.clients, keyed, |row| row[4] = Value::Null),
            sites::LIST => select(&self.sites, |row| row[0] == p[0] && row[2] == p[1]),
            sites::GET => select(&self.sites, keyed),
            sites::ADD => {
                self.sites.push([&p[..6], &[Value::Null]].concat());
                Vec::new()
            }
            sites::SAVE => change(
                &mut self.sites,
                |row| keyed(row) && row[2] == p[2],
                |row| row[3..6].clone_from_slice(&p[3..6]),
            ),
            sites::DEACTIVATE => change(&mut self.sites, keyed, deactivate(&p[2])),
            _ => Vec::new(),
        })
    }
}

type TestHost = memory::TestHost<Store>;

#[test]
fn a_client_is_saved_listed_got_and_renamed() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();

    let id = ok(send(&openworks, "/clients/save", "owner", "\nAcme\nhost-7"));
    let beta = ok(send(&openworks, "/clients/save", "owner", "\nBeta"));

    assert_eq!(
        ok(send(&openworks, "/clients/list", "viewer", "")),
        format!(
            r#"[{{"id":"{id}","name":"Acme","host_ref":"host-7","deactivated_at":null,"ext":{{}}}},{{"id":"{beta}","name":"Beta","host_ref":null,"deactivated_at":null,"ext":{{}}}}]"#
        )
    );
    assert_eq!(
        ok(send(&openworks, "/clients/save", "owner", &format!("{id}\nAcme Two\n"))),
        id
    );
    assert_eq!(
        ok(send(&openworks, "/clients/get", "viewer", &id)),
        format!(r#"[{{"id":"{id}","name":"Acme Two","host_ref":null,"deactivated_at":null,"ext":{{}}}}]"#)
    );
    assert_eq!(send(&openworks, "/clients/get", "viewer", "nobody").status, 404);
    assert_eq!(send(&openworks, "/clients/save", "owner", "nobody\nX").status, 404);
    assert_eq!(send(&openworks, "/clients/save", "owner", "\n  \n").status, 400);
    assert_eq!(send(&openworks, "/clients/save", "viewer", "\nAcme").status, 403);
    assert_eq!(ok(send(&openworks, "/clients/list", "other", "")), "[]");
    assert_eq!(host.store().trail.audits, 3);
    assert_eq!(host.store().trail.events.len(), 3);
}

#[test]
fn a_client_is_retired_once_keeps_its_first_time_and_is_restored() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let id = ok(send(&openworks, "/clients/save", "owner", "\nAcme"));

    ok(send(&openworks, "/clients/retire", "owner", &id));
    host.set_clock(5);
    ok(send(&openworks, "/clients/retire", "owner", &id));

    assert!(ok(send(&openworks, "/clients/get", "owner", &id)).contains(&format!(r#""deactivated_at":{T0},"#)));
    assert_eq!(ok(send(&openworks, "/clients/list", "owner", "")), "[]");
    assert!(ok(send(&openworks, "/clients/list", "owner", "yes")).contains(&id));
    assert_eq!(send(&openworks, "/clients/retire", "other", &id).status, 404);
    assert_eq!(send(&openworks, "/clients/retire", "manager", &id).status, 403);
    assert_eq!(host.store().trail.events.last().unwrap().0, text("clients.retire"));

    ok(send(&openworks, "/clients/restore", "owner", &id));
    assert!(ok(send(&openworks, "/clients/list", "owner", "")).contains(&id));
    assert_eq!(host.store().trail.events.last().unwrap().0, text("clients.restore"));
}

#[test]
fn a_host_syncs_its_clients_by_reference_and_twice_does_what_once_did() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let (by, org) = (Id("host".to_owned()), Id("o1".to_owned()));

    let first = openworks
        .sync_client(by.clone(), org.clone(), "cust-1", "Acme")
        .unwrap();
    let again = openworks
        .sync_client(by.clone(), org.clone(), "cust-1", "Acme Ltd")
        .unwrap();
    let routed = ok(send(&openworks, "/clients/sync", "owner", "cust-1\nAcme Group"));

    assert_eq!((again.as_str(), routed.as_str()), (first.as_str(), first.as_str()));
    assert_eq!(
        ok(send(&openworks, "/clients/list", "owner", "")),
        format!(r#"[{{"id":"{first}","name":"Acme Group","host_ref":"cust-1","deactivated_at":null,"ext":{{}}}}]"#)
    );
    assert_eq!(
        openworks.sync_client(by, org, "", "Nameless"),
        Err(Fail::Invalid("a synced client needs a host_ref".to_owned()))
    );
    let events = &host.store().trail.events;
    assert_eq!(events.len(), 3);
    assert_eq!(events[0], (text("clients.sync"), text("cust-1\nAcme")));
}

#[test]
fn a_site_lives_under_a_client_with_an_address_and_a_map_link() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let client = ok(send(&openworks, "/clients/save", "owner", "\nAcme"));
    let map = "https://maps.example/?q=1";

    let site = ok(send(
        &openworks,
        "/sites/save",
        "owner",
        &format!("\n{client}\nYard\n1 Main Road\n{map}"),
    ));
    ok(send(
        &openworks,
        "/sites/save",
        "owner",
        &format!("{site}\n{client}\nYard\n2 Main Road\n{map}"),
    ));

    let expected = format!(
        r#"[{{"id":"{site}","client_id":"{client}","name":"Yard","address":"2 Main Road","map_url":"{map}","deactivated_at":null,"ext":{{}}}}]"#
    );
    assert_eq!(ok(send(&openworks, "/sites/list", "viewer", &client)), expected);
    assert_eq!(ok(send(&openworks, "/sites/get", "viewer", &site)), expected);
    assert_eq!(ok(send(&openworks, "/sites/list", "viewer", "nobody")), "[]");
    assert_eq!(send(&openworks, "/sites/save", "owner", "\nnobody\nYard").status, 404);
    assert_eq!(
        send(&openworks, "/sites/save", "owner", &format!("{site}\nnobody\nYard")).status,
        404
    );
    assert_eq!(
        send(
            &openworks,
            "/sites/save",
            "owner",
            &format!("\n{client}\nYard\n\nnot a link")
        )
        .status,
        400
    );
    ok(send(&openworks, "/sites/deactivate", "owner", &site));
    assert!(ok(send(&openworks, "/sites/get", "viewer", &site)).contains(&format!(r#""deactivated_at":{T0},"#)));
    assert_eq!(send(&openworks, "/sites/get", "other", &site).status, 404);
}
