#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::env;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use openworks::{Host, Openworks, Request, Response};
use openworks_core::{Id, Value};
use openworks_server::Store;
use signed::Signed;

mod signed;

const SEED: [&str; 9] = [
    "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)",
    "insert into works.members (org_id, email, person_id, role) values ($1, 'ada@o.test', 'person:ada@o.test', 'member'), ($1, 'bo@o.test', 'person:bo@o.test', 'member')",
    "insert into works.workers (org_id, worker_id, name, person_id) values ($1, 'w1', 'Ada Silva', 'person:ada@o.test')",
    "insert into works.stages (org_id, stage_key, name, kind) values ($1, 'open', 'Open', 'open')",
    "insert into works.projects (org_id, project_id, name, stage_key) values ($1, 'p1', 'Plant', 'open')",
    "insert into works.jobs (org_id, job_id, project_id, number, status) values ($1, 'j1', 'p1', 'J-1', 'open')",
    "insert into works.attachments (org_id, attachment_id, tag, name, size, at) values ($1, 'sig', 'inspections', 'sig.png', 1, 1), ($1, 'signed', 'inspections', 'gate.jpg', 1, 2)",
    "insert into works.inspections (org_id, inspection_id, number, job_id, template_key, template_name, template_version, inspector, status, started_at, finished_at, signature, version) values ($1, 'i1', 'I-1', 'j1', 't', 'Walk', 1, 'person:ada@o.test', 'finished', 1, 2, 'sig', 2)",
    "insert into works.inspection_items (org_id, inspection_id, item_key, line, kind, label) values ($1, 'i1', 'gate', 1, 'photo', 'Gate'); insert into works.inspection_photos (org_id, attachment_id, inspection_id, item_key) values ($1, 'signed', 'i1', 'gate')",
];

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const ADA: &str = "ada@o.test";

const BO: &str = "bo@o.test";

static KEYS: AtomicU32 = AtomicU32::new(0);

fn store() -> (Store, Id, MutexGuard<'static, ()>) {
    let alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let url = env::var("OPENWORKS_TEST_DATABASE_URL").expect("OPENWORKS_TEST_DATABASE_URL names the test Postgres");
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("photos-files");
    let store = Store::connect(&url, files).unwrap();
    store.migrate().unwrap();
    let org = (&store).id();
    let seed: Vec<&str> = SEED.iter().flat_map(|s| s.split("; ")).collect();
    (&store)
        .transact(&mut |tx| {
            for statement in &seed {
                tx.run(statement, &[Value::Text(org.0.clone())])?;
            }
            Ok(())
        })
        .unwrap();
    (store, org, alone)
}

fn send(store: &Store, org: &Id, path: &str, who: &str, body: &str) -> Response {
    let host = Signed {
        store,
        org: org.clone(),
    };
    Openworks::new(&host).build().unwrap().handle(&Request {
        path: path.to_owned(),
        credential: who.to_owned(),
        idempotency_key: Some(KEYS.fetch_add(1, Ordering::SeqCst).to_string()),
        body: body.to_owned(),
    })
}

fn ok(response: Response) -> String {
    assert_eq!(response.status, 200, "{}", response.body);
    response.body
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_mark_on_an_image_attachment_is_still_there_on_reload_with_its_author_and_only_its_author_changes_it() {
    let (store, org, _alone) = store();
    let photo = ok(send(&store, &org, "/files/attach", ADA, "site\nwall.jpg\nIMAGE wall"));
    let arrow = ok(send(
        &store,
        &org,
        "/photos/mark",
        ADA,
        &format!("{photo}\narrow\n0.9 0.62\n0.785 0.42\n"),
    ));
    let note = ok(send(
        &store,
        &org,
        "/photos/mark",
        BO,
        &format!("{photo}\ntext\n0.5 0.8\n\nvalve V-12 weeping"),
    ));

    let reloaded = ok(send(&store, &org, "/photos/marks", BO, &photo));
    let (made_arrow, made_note) = (made(&reloaded, &arrow), made(&reloaded, &note));
    assert_eq!(
        reloaded,
        format!(
            r#"[{{"id":"{arrow}","kind":"arrow","at_x":9000,"at_y":6200,"to_x":7850,"to_y":4200,"text":"","author":"person:ada@o.test","name":"Ada Silva","made_at":{made_arrow},"yours":0,"ext":{{}}}},{{"id":"{note}","kind":"text","at_x":5000,"at_y":8000,"to_x":null,"to_y":null,"text":"valve V-12 weeping","author":"person:bo@o.test","name":"bo@o.test","made_at":{made_note},"yours":1,"ext":{{}}}}]"#
        )
    );

    assert_eq!(send(&store, &org, "/photos/remove", BO, &arrow).status, 400);
    assert_eq!(
        send(&store, &org, "/photos/move", BO, &format!("{arrow}\n0.1 0.1\n0.2 0.2")).status,
        400
    );
    ok(send(
        &store,
        &org,
        "/photos/move",
        ADA,
        &format!("{arrow}\n0.1 0.1\n0.2 0.2"),
    ));
    ok(send(&store, &org, "/photos/remove", BO, &note));
    let left = ok(send(&store, &org, "/photos/marks", ADA, &photo));
    assert!(
        left.contains(r#""at_x":1000,"at_y":1000,"to_x":2000,"to_y":2000"#),
        "{left}"
    );
    assert!(!left.contains(&note), "{left}");
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_photo_counts_its_marks_and_its_after_and_a_signed_inspection_s_photo_takes_no_mark_or_after() {
    let (store, org, _alone) = store();
    let before = ok(send(
        &store,
        &org,
        "/files/attach",
        ADA,
        "site\ncolumn.jpg\nIMAGE before",
    ));
    let after = ok(send(
        &store,
        &org,
        "/files/attach",
        ADA,
        "site\ncolumn-after.jpg\nIMAGE after",
    ));
    ok(send(
        &store,
        &org,
        "/photos/mark",
        ADA,
        &format!("{before}\nellipse\n0.38 0.25\n0.54 0.74"),
    ));
    assert_eq!(
        ok(send(&store, &org, "/photos/after", ADA, &format!("{before}\n{after}"))),
        before
    );

    assert_eq!(
        ok(send(&store, &org, "/photos/counts", BO, &format!("{before}\n{after}"))),
        format!(
            r#"[{{"id":"{before}","marks":1,"after":"{after}","before":null,"signed":0,"ext":{{}}}},{{"id":"{after}","marks":0,"after":null,"before":"{before}","signed":0,"ext":{{}}}}]"#
        )
    );

    let refused = [
        send(&store, &org, "/photos/mark", ADA, "signed\narrow\n0.1 0.1\n0.2 0.2"),
        send(&store, &org, "/photos/after", ADA, &format!("signed\n{after}")),
        send(
            &store,
            &org,
            "/photos/mark",
            ADA,
            &format!("{before}\ntext\n0.1 0.1\n0.2 0.2\nnote"),
        ),
        send(
            &store,
            &org,
            "/photos/mark",
            ADA,
            &format!("{before}\narrow\n1.2 0.1\n0.2 0.2"),
        ),
    ];
    assert_eq!(
        refused.iter().map(|r| r.status).collect::<Vec<_>>(),
        [400, 400, 400, 400]
    );
    assert!(refused[0].body.contains("read only"), "{}", refused[0].body);
    assert_eq!(send(&store, &org, "/photos/marks", ADA, "nothing").status, 404);
}

fn made(page: &str, id: &str) -> String {
    let from = page.find(&format!(r#""id":"{id}""#)).unwrap();
    let rest = &page[from..];
    let at = rest.find(r#""made_at":"#).unwrap() + r#""made_at":"#.len();
    rest[at..].split(',').next().unwrap().to_owned()
}
