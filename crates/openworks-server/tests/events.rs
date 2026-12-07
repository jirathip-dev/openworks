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
use openworks_core::Value;
use openworks_server::Store;

const ORG: &str = "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)";

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn migrating_rewrites_an_old_file_event_to_the_file_s_id_name_type_and_size_without_its_content() {
    let url = env::var("OPENWORKS_TEST_DATABASE_URL")
        .expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to");
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("events-files");
    let store = &Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let org = text(&store.id().0);
    let event = |kind: &str, body: &str| [text(&store.id().0), org.clone(), text(kind), text(body), Value::Int(7)];
    store
        .transact(&mut |tx| {
            tx.run(ORG, std::slice::from_ref(&org))?;
            for (id, tag, name) in [("a1", "job-7", "Plan.PDF"), ("a2", "daily_reports/r6", "wall")] {
                tx.run(
                    openworks_db::attachments::ADD,
                    &[
                        org.clone(),
                        text(id),
                        text(tag),
                        text(name),
                        Value::Int(11),
                        Value::Int(7),
                    ],
                )?;
            }
            tx.run(
                openworks_db::EVENT,
                &event("files.attach", "job-7\nPlan.PDF\nsecret plan"),
            )?;
            tx.run(
                openworks_db::EVENT,
                &event("daily_reports.photo_add", "r6\nt1\nwall\nsecret wall"),
            )?;
            tx.run(openworks_db::EVENT, &event("projects.save", "p1\nPlant"))?;
            Ok(())
        })
        .unwrap();

    store.migrate().unwrap();
    store.migrate().unwrap();

    let mut bodies = Vec::new();
    store
        .transact(&mut |tx| {
            bodies = tx.run(
                openworks_db::events::SINCE,
                &[org.clone(), Value::Int(0), Value::Int(10)],
            )?;
            Ok(())
        })
        .unwrap();
    let bodies: Vec<&Value> = bodies.iter().map(|row| &row[3]).collect();
    assert_eq!(
        bodies,
        [
            &text(r#"{"id":"a1","name":"Plan.PDF","type":"pdf","size":11}"#),
            &text(r#"{"id":"a2","name":"wall","type":"","size":11}"#),
            &text("p1\nPlant"),
        ]
    );
}
