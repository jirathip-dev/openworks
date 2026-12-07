#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::env;
use std::path::PathBuf;

use openworks_server::http::{Answer, Asked};
use openworks_server::{Mode, Server, Store, web};
use postgres::{Client, NoTls};
use serde_json::{Value as Json, json};

const ORG_TABLES: &str = "select table_name::text from information_schema.columns \
    where table_schema = 'works' and column_name = 'org_id' \
    and table_name not in ('audit', 'events', 'idempotency') order by table_name";

fn ask(server: &Server, path: &str, token: &str, body: &str) -> Answer {
    server.answer(&Asked {
        method: "POST".to_owned(),
        path: path.to_owned(),
        headers: vec![("Authorization".to_owned(), format!("Bearer {token}"))],
        body: body.as_bytes().to_vec(),
    })
}

fn said(answer: &Answer) -> String {
    String::from_utf8(answer.body.clone()).unwrap()
}

fn try_it(server: &Server, email: &str) -> (String, String) {
    let answer = ask(server, "/auth/demo", "", &json!({"email": email}).to_string());
    assert_eq!(answer.status, 200, "{}", said(&answer));
    let visitor: Json = serde_json::from_slice(&answer.body).unwrap();
    let field = |name: &str| visitor[name].as_str().unwrap().to_owned();
    (field("org"), field("token"))
}

fn one(db: &mut Client, sql: &str, org: &str) -> String {
    db.query_one(sql, &[&org]).unwrap().get(0)
}

fn content(db: &mut Client, org: &str) -> Vec<(String, String)> {
    let tables: Vec<String> = db
        .query(ORG_TABLES, &[])
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect();
    tables
        .into_iter()
        .map(|table| {
            let sql = format!(
                "select coalesce(jsonb_agg(kept order by kept::text), '[]')::text from ( \
                 select (select jsonb_object_agg(key, value) from jsonb_each(to_jsonb(t)) \
                 where key not in ('at', 'cause', 'link', 'fields') and key not like '%\\_id' and key not like '%\\_at') as kept \
                 from works.{table} t where org_id = $1) rows"
            );
            let rows = one(db, &sql, org);
            (table, rows)
        })
        .collect()
}

fn owns_only_their_sandbox(server: &Server, db: &mut Client, (org, token): (&str, &str), email: &str, other: &str) {
    assert_eq!(
        one(db, "select role from works.members where org_id = $1", org),
        "owner"
    );
    assert_eq!(one(db, "select email from works.members where org_id = $1", org), email);
    let orgs = said(&ask(server, "/orgs/list", token, ""));
    assert!(orgs.contains("Sample Builders Co., Ltd."), "{orgs}");
    assert!(orgs.contains(&format!("\"{org}\"")), "{orgs}");
    assert!(!orgs.contains(&format!("\"{other}\"")), "{orgs}");
}

fn seeded(db: &mut Client, org: &str) -> Vec<(String, String)> {
    let seeded = content(db, org);
    let filled: Vec<&str> = seeded
        .iter()
        .filter(|(_, rows)| rows != "[]")
        .map(|(table, _)| table.as_str())
        .collect();
    for table in [
        "daily_reports",
        "jobs",
        "projects",
        "report_hours",
        "stages",
        "tasks",
        "teams",
        "workers",
    ] {
        assert!(filled.contains(&table), "the seed writes no {table}: {filled:?}");
    }
    seeded
}

fn reads_none_of_the_other(server: &Server, db: &mut Client, ann: (&str, &str), bob: (&str, &str)) {
    for ((reader, token), (owner, _)) in [(ann, bob), (bob, ann)] {
        let workers = said(&ask(server, "/workers/list", token, ""));
        assert!(workers.contains("Somchai S."), "{workers}");
        for row in db
            .query("select worker_id from works.workers where org_id = $1", &[&owner])
            .unwrap()
        {
            let id: String = row.get(0);
            assert!(
                !workers.contains(&format!("\"{id}\"")),
                "{reader} reads {owner}'s worker {id}"
            );
        }
        let job = one(db, "select job_id from works.jobs where org_id = $1 limit 1", owner);
        assert_eq!(ask(server, "/jobs/get", token, &job).status, 404);
        let own = one(db, "select job_id from works.jobs where org_id = $1 limit 1", reader);
        assert_eq!(ask(server, "/jobs/get", token, &own).status, 200);
    }
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn try_it_seeds_one_sandbox_per_visitor_up_to_the_cap_and_the_reset_wipes_them_all() {
    let url = env::var("OPENWORKS_TEST_DATABASE_URL")
        .expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to");
    let store = Store::connect(&url, PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo-files")).unwrap();
    let mut db = Client::connect(&url, NoTls).unwrap();
    store.migrate().unwrap();
    db.execute("delete from server.demo_seed", &[]).unwrap();
    assert_eq!(
        store.reset_demo().unwrap_err().to_string(),
        "invalid: this database holds no demo seed; refusing to wipe it"
    );
    store.mark_demo().unwrap();
    store.reset_demo().unwrap();
    let server = Server::new(&store, Mode::Demo { sandboxes: 3 }, PathBuf::from("no-bundle")).unwrap();

    let (ann, ann_token) = try_it(&server, "Ann@visitor.test");
    let (bob, bob_token) = try_it(&server, "bob@visitor.test");
    let (again, _) = try_it(&server, "ann@visitor.test");
    let full = ask(
        &server,
        "/auth/demo",
        "",
        &json!({"email": "cy@visitor.test"}).to_string(),
    );

    assert_eq!(full.status, 503);
    assert!(full.kind.starts_with("text/html"));
    assert_eq!(said(&full), web::FULL);
    assert!(said(&full).contains("The demo is full"));

    owns_only_their_sandbox(&server, &mut db, (&ann, &ann_token), "ann@visitor.test", &bob);
    owns_only_their_sandbox(&server, &mut db, (&bob, &bob_token), "bob@visitor.test", &ann);
    let seeded = seeded(&mut db, &ann);
    assert_eq!(seeded, content(&mut db, &again));
    reads_none_of_the_other(&server, &mut db, (&ann, &ann_token), (&bob, &bob_token));

    store.reset_demo().unwrap();

    assert!(store.demo_seeded().unwrap());
    let orgs: i64 = db.query_one("select count(*) from works.orgs", &[]).unwrap().get(0);
    assert_eq!(orgs, 0);
    assert_eq!(ask(&server, "/orgs/list", &ann_token, "").status, 401);
    let (after, _) = try_it(&server, "ann@visitor.test");
    assert_eq!(content(&mut db, &after), seeded);
}
