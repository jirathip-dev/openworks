#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::env;
use std::path::PathBuf;

use openworks::Host;
use openworks_core::{Fail, Row, Value};
use openworks_db::{document_types, required_documents, worker_documents};
use openworks_server::Store;

const SEED: [&str; 7] = [
    "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)",
    "insert into works.workers (org_id, worker_id, name) values ($1, 'w1', 'Ana'), ($1, 'w2', 'Ben')",
    "insert into works.document_types (org_id, type_key, name, sort) values ($1, 'rigging', 'Rigging', 2), ($1, 'first_aid', 'First aid', 1)",
    "insert into works.stages (org_id, stage_key, name, kind) values ($1, 'open', 'Open', 'open')",
    "insert into works.projects (org_id, project_id, name, stage_key) values ($1, 'p1', 'Plant', 'open')",
    "insert into works.jobs (org_id, job_id, project_id, number, status) values ($1, 'j1', 'p1', 'J-1', 'open')",
    "insert into works.attachments (org_id, attachment_id, tag, name, size, at) select $1, 'a' || n, 'documents/w1', 'a' || n || '.pdf', 10, n from generate_series(1, 6) n",
];

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn run(store: &Store, sql: &'static str, params: &[Value]) -> Result<Vec<Row>, Fail> {
    let mut rows = Vec::new();
    store.transact(&mut |tx| {
        rows = tx.run(sql, params)?;
        Ok(())
    })?;
    Ok(rows)
}

fn seeded() -> (Store, Value) {
    let url = env::var("OPENWORKS_TEST_DATABASE_URL").expect("OPENWORKS_TEST_DATABASE_URL names the test Postgres");
    let store = Store::connect(&url, PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("documents-files")).unwrap();
    store.migrate().unwrap();
    let org = text(&(&store).id().0);
    for statement in SEED {
        run(&store, statement, std::slice::from_ref(&org)).unwrap();
    }
    (store, org)
}

fn add(store: &Store, org: &Value, (id, worker, kind, file, replaces): (&str, &str, &str, &str, Option<&str>)) -> bool {
    let at = Value::Int(i64::from(id.as_bytes()[1] - b'0'));
    let (expires, by) = (text("2027-03-10"), text("p1"));
    let replaces = replaces.map_or(Value::Null, text);
    let params = [
        org.clone(),
        text(id),
        text(worker),
        text(kind),
        text(file),
        expires,
        replaces,
        by,
        at,
        text(&format!("N-{id}")),
        Value::Null,
    ];
    run(store, worker_documents::ADD, &params).is_ok()
}

const CHAIN: [(&str, &str, &str, &str, Option<&str>); 2] = [
    ("d1", "w1", "first_aid", "a1", None),
    ("d2", "w1", "first_aid", "a2", Some("d1")),
];

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_database_keeps_one_unforked_chain_per_worker_and_type() {
    let (store, org) = seeded();
    let added = [
        CHAIN[0],
        CHAIN[1],
        ("d3", "w1", "first_aid", "a3", None),
        ("d4", "w1", "first_aid", "a4", Some("d1")),
        ("d5", "w2", "first_aid", "a5", Some("d2")),
        ("d6", "w1", "rigging", "a6", Some("d2")),
        ("d7", "w1", "first_aid", "a2", Some("d2")),
        ("d8", "w1", "first_aid", "a6", Some("d8")),
    ]
    .map(|document| add(&store, &org, document));
    assert_eq!(added, [true, true, false, false, false, false, false, false]);
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_database_reads_the_current_document_its_earlier_versions_and_a_job_s_required_types() {
    let (store, org) = seeded();
    assert!(CHAIN.iter().all(|document| add(&store, &org, *document)));
    run(
        &store,
        required_documents::ADD,
        &[org.clone(), text("j1"), text(""), text("rigging")],
    )
    .unwrap();
    run(
        &store,
        required_documents::ADD,
        &[org.clone(), text("j1"), text("Lead"), text("first_aid")],
    )
    .unwrap();

    let read = |sql: &'static str, params: &[&str]| {
        let params: Vec<Value> = [org.clone()]
            .into_iter()
            .chain(params.iter().map(|p| text(p)))
            .collect();
        run(&store, sql, &params).unwrap()
    };
    assert_eq!(read(worker_documents::CURRENT, &["d1"]), Vec::<Row>::new());
    assert_eq!(read(worker_documents::NUMBER, &["d1"]), [[text("N-d1")]]);
    let (day, p1, size) = (text("2027-03-10"), text("p1"), Value::Int(10));
    let held = [
        text("d2"),
        text("first_aid"),
        text("a2.pdf"),
        size.clone(),
        day.clone(),
        p1.clone(),
        Value::Int(2),
        Value::Int(1),
        text("N-d2"),
        Value::Null,
        Value::Null,
    ];
    assert_eq!(read(worker_documents::HELD, &["w1"]), [held]);
    let earlier = [
        text("d1"),
        text("a1.pdf"),
        size,
        day,
        p1.clone(),
        Value::Int(1),
        p1,
        Value::Int(2),
        text("N-d1"),
        Value::Null,
        Value::Null,
    ];
    assert_eq!(read(worker_documents::EARLIER, &["w1", "first_aid"]), [earlier]);
    let required = read(required_documents::LIST, &["j1"]);
    assert_eq!(
        required,
        [vec![text("Lead"), text("first_aid")], vec![text(""), text("rigging")]]
    );
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_database_retires_a_document_type_keeping_the_first_time_and_restores_it() {
    let (store, org) = seeded();
    let call =
        |sql: &'static str, params: &[Value]| run(&store, sql, &[std::slice::from_ref(&org), params].concat()).unwrap();
    let rigging = |retired: Value| [text("rigging"), text("Rigging"), Value::Int(2), retired];
    assert_eq!(
        call(document_types::RETIRE, &[text("rigging"), Value::Int(5)]),
        [[text("rigging")]]
    );
    call(document_types::RETIRE, &[text("rigging"), Value::Int(9)]);
    assert_eq!(call(document_types::GET, &[text("rigging")]), [rigging(Value::Int(5))]);
    assert_eq!(call(document_types::RESTORE, &[text("rigging")]), [[text("rigging")]]);
    assert_eq!(call(document_types::GET, &[text("rigging")]), [rigging(Value::Null)]);
    assert_eq!(
        call(document_types::RETIRE, &[text("none"), Value::Int(5)]),
        Vec::<Row>::new()
    );
}

type Imported<'a> = (&'a str, Option<&'a str>, Option<&'a str>, &'a str, Option<&'a str>);

fn import(store: &Store, org: &Value, (id, file, link, source, replaces): Imported) -> bool {
    let optional = |value: Option<&str>| value.map_or(Value::Null, text);
    let [nothing, at, by] = [Value::Null, Value::Int(7), text("p1")];
    let (who, what) = (text("w2"), text("first_aid"));
    let row = [
        org.clone(),
        text(id),
        who,
        what,
        optional(file),
        nothing.clone(),
        optional(replaces),
        by,
        at,
    ];
    let params = [&row[..], &[nothing.clone(), nothing, optional(link), text(source)]].concat();
    run(store, worker_documents::IMPORT, &params).is_ok()
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_database_imports_a_source_once_and_keeps_a_link_in_place_of_a_file() {
    let (store, org) = seeded();
    let link = "https://files.example/w2.pdf";
    let tried = [
        ("i1", None, Some(link), "src-1", None),
        ("i2", Some("a5"), None, "src-1", None),
        ("i3", None, None, "src-3", None),
        ("i4", Some("a5"), Some(link), "src-4", None),
        ("i5", Some("a5"), None, "src-5", Some("i1")),
    ]
    .map(|document| import(&store, &org, document));
    assert_eq!(tried, [true, true, false, false, true]);
    let read = |sql: &'static str, params: &[&str]| {
        let params: Vec<Value> = [org.clone()]
            .into_iter()
            .chain(params.iter().map(|p| text(p)))
            .collect();
        run(&store, sql, &params).unwrap()
    };
    let replaced = [text("i1"), text("w2"), text("first_aid"), Value::Int(1)];
    assert_eq!(read(worker_documents::SOURCE, &["src-1"]), [replaced]);
    assert_eq!(read(worker_documents::SOURCE, &["src-9"]), Vec::<Row>::new());
    let earlier = read(worker_documents::EARLIER, &["w2", "first_aid"]);
    let shown = |row: &Row| [0, 1, 2, 10].map(|at| row[at].clone());
    assert_eq!(
        earlier.iter().map(shown).collect::<Vec<_>>(),
        [[text("i1"), Value::Null, Value::Null, text(link)]]
    );
    let held = read(worker_documents::HELD, &["w2"]);
    assert_eq!(
        held.iter().map(shown).collect::<Vec<_>>(),
        [[text("i5"), text("a5.pdf"), Value::Int(10), Value::Null]]
    );
}
