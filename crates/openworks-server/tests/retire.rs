#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod issuer_double;

use std::env;
use std::path::PathBuf;

use issuer_double::{CLIENT, claims, signed, start};
use openworks::Host;
use openworks_core::{Id, Row, Value};
use openworks_server::http::{Answer, Asked};
use openworks_server::{Issuer, Mode, Server, Store};
use serde_json::{Value as Json, json};

const SEED: [&str; 5] = [
    "insert into works.stages (org_id, stage_key, name, kind) values ($1, 'open', 'Open', 'open')",
    "insert into works.projects (org_id, project_id, name, stage_key) values ($1, 'reported', 'Reported', 'open'), ($1, 'quiet', 'Quiet', 'open')",
    "insert into works.jobs (org_id, job_id, project_id, number, status, planned_start, planned_end) values ($1, 'j1', 'reported', 'J-1', 'open', '2026-01-05', '2026-01-09'), ($1, 'j2', 'quiet', 'J-2', 'open', '2026-01-05', '2026-01-09'), ($1, 'j3', 'quiet', 'J-3', 'open', '2026-01-05', '2026-01-09')",
    "insert into works.daily_reports (org_id, report_id, job_id, day, number, status, version) values ($1, 'r1', 'j1', '2026-01-05', 'R-1', 'draft', 1)",
    "insert into works.equipment_bookings (org_id, booking_id, equipment_id, job_id, starts_on, ends_on) select org_id, 'b1', equipment_id, 'j1', '2026-01-05', '2026-01-06' from works.equipment where org_id = $1",
];

const TRAIL: &str = "select person_id, operation, at from works.audit where org_id = $1 order by at, operation";

fn ask(server: &Server, path: &str, token: &str, body: &str) -> Answer {
    server.answer(&Asked {
        method: "POST".to_owned(),
        path: path.to_owned(),
        headers: vec![
            ("Authorization".to_owned(), format!("Bearer {token}")),
            ("Idempotency-Key".to_owned(), format!("{path} {body}")),
        ],
        body: body.as_bytes().to_vec(),
    })
}

fn said(answer: &Answer) -> String {
    String::from_utf8(answer.body.clone()).unwrap()
}

fn ok(server: &Server, path: &str, token: &str, body: &str) -> String {
    let answer = ask(server, path, token, body);
    assert_eq!(answer.status, 200, "{path} {body}: {}", said(&answer));
    said(&answer)
}

fn status(server: &Server, path: &str, token: &str, body: &str) -> u16 {
    ask(server, path, token, body).status
}

fn sign_in(server: &Server, store: &Store, org: &Id, issuer: &str, email: &str) -> Answer {
    let now = (&store).now() / 1000;
    let token = json!({"org": org.0, "id_token": signed(&claims(issuer, email, now + 60))});
    ask(server, "/auth/sign-in", "", &token.to_string())
}

fn token(answer: &Answer) -> String {
    assert_eq!(answer.status, 200, "{}", said(answer));
    let body: Json = serde_json::from_slice(&answer.body).unwrap();
    body["token"].as_str().unwrap().to_owned()
}

fn run(store: &Store, sql: &'static str, params: &[Value]) -> Vec<Row> {
    let mut rows = Vec::new();
    (&store)
        .transact(&mut |tx| {
            rows = tx.run(sql, params)?;
            Ok(())
        })
        .unwrap();
    rows
}

fn retires_and_restores(server: &Server, owner: &str, manager: &str, kind: &str, id: &str, name: &str) {
    let (list, retire, restore) = (
        format!("/{kind}/list"),
        format!("/{kind}/retire"),
        format!("/{kind}/restore"),
    );
    assert!(ok(server, &list, owner, "").contains(name), "{kind}");
    assert_eq!(status(server, &retire, manager, id), 403, "{kind}");
    ok(server, &retire, owner, id);
    ok(server, &retire, owner, id);
    assert!(!ok(server, &list, owner, "").contains(name), "{kind}");
    assert!(ok(server, &list, owner, "yes").contains(name), "{kind}");
    assert_eq!(status(server, &restore, manager, id), 403, "{kind}");
    ok(server, &restore, owner, id);
    assert!(ok(server, &list, owner, "").contains(name), "{kind}");
    assert!(!ok(server, &list, owner, "yes").contains(name), "{kind}");
    ok(server, &retire, owner, id);
}

fn deletes_and_restores_projects_and_jobs(server: &Server, owner: &str, manager: &str) {
    let refused = ask(server, "/projects/delete", owner, "reported");
    assert_eq!(refused.status, 400, "{}", said(&refused));
    assert!(said(&refused).contains("has a report"));
    assert_eq!(status(server, "/jobs/delete", owner, "j1"), 400);
    assert_eq!(status(server, "/projects/delete", manager, "quiet"), 403);
    assert_eq!(status(server, "/jobs/delete", manager, "j2"), 403);

    ok(server, "/jobs/delete", owner, "j3");
    assert!(!ok(server, "/jobs/list", owner, "quiet").contains("\"j3\""));
    assert_eq!(status(server, "/jobs/get", owner, "j3"), 404);
    ok(server, "/projects/delete", owner, "quiet");
    ok(server, "/projects/delete", owner, "quiet");
    assert!(!ok(server, "/projects/list", owner, "").contains("Quiet"));
    assert!(ok(server, "/projects/list", owner, "").contains("Reported"));
    assert_eq!(status(server, "/projects/get", owner, "quiet"), 404);
    assert_eq!(status(server, "/jobs/get", owner, "j2"), 404);
    assert!(!ok(server, "/jobs/board", owner, "2026-01-05\n2026-01-09").contains("J-2"));
    assert_eq!(status(server, "/jobs/restore", owner, "j3"), 404);

    assert_eq!(status(server, "/projects/restore", manager, "quiet"), 403);
    ok(server, "/projects/restore", owner, "quiet");
    assert!(ok(server, "/projects/get", owner, "quiet").contains("Quiet"));
    assert!(ok(server, "/jobs/get", owner, "j2").contains("J-2"));
    assert_eq!(status(server, "/jobs/get", owner, "j3"), 404);
    ok(server, "/jobs/restore", owner, "j3");
    assert!(ok(server, "/jobs/list", owner, "quiet").contains("\"j3\""));
}

fn retires_and_restores_a_member(
    server: &Server,
    store: &Store,
    org: &Id,
    issuer: &str,
    tokens: [&str; 2],
    team: &str,
) -> String {
    let [owner, manager] = tokens;
    assert_eq!(status(server, "/orgs/retire-member", manager, "owner@o.test"), 403);
    assert_eq!(status(server, "/orgs/retire-member", owner, "owner@o.test"), 400);
    ok(server, "/orgs/retire-member", owner, "ann@o.test");
    assert_eq!(status(server, "/orgs/list", manager, ""), 403);
    assert_eq!(sign_in(server, store, org, issuer, "ann@o.test").status, 403);
    assert_eq!(ok(server, "/orgs/members", owner, ""), "owner@o.test owner");
    assert_eq!(ok(server, "/orgs/members", owner, "yes"), "ann@o.test manager");
    ok(server, "/orgs/restore-member", owner, "ann@o.test");
    let manager = token(&sign_in(server, store, org, issuer, "ann@o.test"));
    assert!(ok(server, "/orgs/members", &manager, "").contains("ann@o.test manager"));
    ok(server, "/teams/save", &manager, "\nDay crew");
    assert_eq!(status(server, "/teams/restore", &manager, team), 403);
    manager
}

fn the_trail_names_the_owner_for_each(store: &Store, org: &Id) {
    let operations: Vec<String> = run(store, TRAIL, &[Value::Text(org.0.clone())])
        .iter()
        .filter_map(|row| match row.as_slice() {
            [Value::Text(person), Value::Text(operation), Value::Int(at)]
                if ["retire", "restore", "delete"]
                    .iter()
                    .any(|word| operation.contains(word)) =>
            {
                assert_eq!((person.as_str(), *at > 0), ("sub-owner@o.test", true), "{operation}");
                Some(operation.clone())
            }
            [Value::Text(_), Value::Text(_), Value::Int(_)] => None,
            _ => panic!("an audit row is a person, an operation and a time: {row:?}"),
        })
        .collect();
    for operation in [
        "teams.retire",
        "teams.restore",
        "equipment.retire",
        "equipment.restore",
        "clients.retire",
        "clients.restore",
        "orgs.retire-member",
        "orgs.restore-member",
        "projects.delete",
        "projects.restore",
        "jobs.delete",
        "jobs.restore",
    ] {
        assert!(
            operations.iter().any(|done| done == operation),
            "{operation} in {operations:?}"
        );
    }
}
#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn an_owner_retires_and_restores_and_deletes_and_restores_and_the_trail_keeps_each() {
    let url = env::var("OPENWORKS_TEST_DATABASE_URL")
        .expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to");
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("retire-files");
    let store = Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let issuer_url = start();
    let issuer = Issuer::discover(&issuer_url, CLIENT).unwrap();
    let server = Server::new(&store, Mode::Issuer(issuer), PathBuf::from("no-bundle")).unwrap();
    let org = server.init("Retiring works", "owner@o.test").unwrap();
    let owner = token(&sign_in(&server, &store, &org, &issuer_url, "owner@o.test"));
    ok(&server, "/orgs/set-member", &owner, "ann@o.test manager");
    let manager = token(&sign_in(&server, &store, &org, &issuer_url, "ann@o.test"));

    let team = ok(&server, "/teams/save", &owner, "\nNight crew");
    let thing = ok(&server, "/equipment/save", &owner, "\nEX-9\nExcavator");
    let client = ok(&server, "/clients/save", &owner, "\nAcme");
    let worker = ok(&server, "/workers/save", &owner, &format!("\nBo\n\n{team}"));
    for statement in SEED {
        run(&store, statement, &[Value::Text(org.0.clone())]);
    }
    retires_and_restores(&server, &owner, &manager, "teams", &team, "Night crew");
    retires_and_restores(&server, &owner, &manager, "equipment", &thing, "EX-9");
    retires_and_restores(&server, &owner, &manager, "clients", &client, "Acme");
    assert!(ok(&server, "/workers/get", &owner, &worker).contains(&team));
    assert!(ok(&server, "/teams/list", &owner, "yes").contains("Night crew"));
    assert!(ok(&server, "/clients/get", &owner, &client).contains("Acme"));
    assert!(ok(&server, "/equipment/timeline", &owner, "2026-01-01\n2026-01-31").contains(&thing));

    let manager = retires_and_restores_a_member(&server, &store, &org, &issuer_url, [&owner, &manager], &team);

    deletes_and_restores_projects_and_jobs(&server, &owner, &manager);

    the_trail_names_the_owner_for_each(&store, &org);
}
