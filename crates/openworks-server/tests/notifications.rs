#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::env;
use std::path::PathBuf;
use std::rc::Rc;

use openworks::{Caller, Files, Host, Openworks, Request, Via};
use openworks_core::{Change, Fail, Hook, Id, Pack, Role, Tx, Value};
use openworks_server::Store;

const SEED: [&str; 8] = [
    "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)",
    "insert into works.stages (org_id, stage_key, name, kind) values ($1, 'open', 'Open', 'open')",
    "insert into works.project_roles (org_id, role_key, name) values ($1, 'lead', 'Lead')",
    "insert into works.projects (org_id, project_id, name, stage_key) values ($1, 'p1', 'Plant', 'open'), ($1, 'p2', 'Depot', 'open')",
    "insert into works.jobs (org_id, job_id, project_id, number, status, planned_start, planned_end) values ($1, 'j1', 'p1', 'J-1', 'open', '2026-01-05', '2026-01-09'), ($1, 'j2', 'p2', 'J-2', 'open', '2026-01-05', '2026-01-09')",
    "insert into works.project_members (org_id, project_id, person_id, role_key) values ($1, 'p1', 'person:member@o.test', 'lead')",
    "insert into works.workers (org_id, worker_id, name, person_id) values ($1, 'ada', 'Ada', 'person:ada@o.test')",
    "insert into works.daily_reports (org_id, report_id, job_id, day, number, version) values ($1, 'r1', 'j1', '2026-01-06', 'R-1', 1)",
];

const OWNER: &str = "owner@o.test";
const MANAGER: &str = "manager@o.test";
const MEMBER: &str = "member@o.test";
const ADA: &str = "ada@o.test";

struct Signed<'a> {
    store: &'a Store,
    org: Id,
}

impl Host for &Signed<'_> {
    fn who(&self, credential: &str) -> Option<Caller> {
        Some(Caller {
            person: Id(format!("person:{credential}")),
            email: credential.to_owned(),
            org: self.org.clone(),
            via: Via::Person,
        })
    }

    fn transact(&self, work: &mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<(), Fail> {
        (&self.store).transact(work)
    }

    fn id(&self) -> Id {
        (&self.store).id()
    }

    fn now(&self) -> i64 {
        (&self.store).now()
    }

    fn files(&self) -> &dyn Files {
        (&self.store).files()
    }

    fn name(&self, key: &str) -> Option<String> {
        (&self.store).name(key)
    }
}

#[derive(Clone, Default)]
struct Seen(Rc<RefCell<Vec<Change>>>);

impl Hook for Seen {
    fn before_commit(&self, change: &Change) -> Result<(), Fail> {
        if change.body.contains("refuse") {
            return Err(Fail::Invalid("the pack refuses".to_owned()));
        }
        Ok(())
    }

    fn after_commit(&self, change: &Change) -> Result<(), Fail> {
        self.0.borrow_mut().push(change.clone());
        Ok(())
    }
}

struct Item {
    id: String,
    kind: String,
    link: String,
    at: i64,
    read: bool,
}

fn database_url() -> String {
    env::var("OPENWORKS_TEST_DATABASE_URL").expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to")
}

fn ok(openworks: &Openworks<&Signed>, path: &str, who: &str, body: &str) -> String {
    let answer = openworks.handle(&Request {
        path: path.to_owned(),
        credential: who.to_owned(),
        idempotency_key: Some(format!("{path} {who} {body}")),
        body: body.to_owned(),
    });
    assert_eq!(answer.status, 200, "{path} as {who}: {}", answer.body);
    answer.body
}

fn notifications(openworks: &Openworks<&Signed>, who: &str) -> (usize, Vec<Item>) {
    let listed = ok(openworks, "/notifications/list", who, "");
    let mut lines = listed.lines();
    let unread = lines.next().unwrap().parse().unwrap();
    let items = lines
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            assert_eq!(cells.len(), 7, "{line}");
            Item {
                id: cells[0].to_owned(),
                kind: cells[1].to_owned(),
                link: cells[4].to_owned(),
                at: cells[5].parse().unwrap(),
                read: !cells[6].is_empty(),
            }
        })
        .collect();
    (unread, items)
}

fn links(openworks: &Openworks<&Signed>, who: &str, kind: &str) -> BTreeSet<String> {
    notifications(openworks, who)
        .1
        .into_iter()
        .filter(|item| item.kind == kind)
        .map(|item| item.link)
        .collect()
}

fn waiting_today(openworks: &Openworks<&Signed>, who: &str) -> BTreeSet<String> {
    ok(openworks, "/today/get", who, "2026-01-01\n2026-12-31")
        .lines()
        .filter_map(|line| match line.split('\t').collect::<Vec<_>>()[..] {
            ["approval", id, _] => Some(format!("/approvals/{id}")),
            _ => None,
        })
        .collect()
}

fn recipients(seen: &Seen, link: &str) -> Vec<String> {
    let mut found: Vec<String> = seen
        .0
        .borrow()
        .iter()
        .filter(|change| change.operation == "notifications.add")
        .map(|change| change.body.split('\t').map(str::to_owned).collect::<Vec<_>>())
        .filter(|cells| cells[6] == link)
        .map(|cells| format!("{} {}", cells[1], cells[2]))
        .collect();
    found.sort();
    found
}

fn agree(openworks: &Openworks<&Signed>) {
    for who in [OWNER, MANAGER, MEMBER, ADA] {
        assert_eq!(waiting_today(openworks, who), links(openworks, who, "waiting"), "{who}");
    }
}

fn set_up(store: &Store) -> Id {
    store.migrate().unwrap();
    let org = (&store).id();
    (&store)
        .transact(&mut |tx| {
            for statement in SEED {
                tx.run(statement, &[Value::Text(org.0.clone())])?;
            }
            Ok(())
        })
        .unwrap();
    org
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn every_kind_of_notification_comes_and_goes_with_its_cause_in_the_change_s_transaction() {
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("notifications-files");
    let store = Store::connect(&database_url(), files).unwrap();
    let org = set_up(&store);
    let host = Signed { store: &store, org };
    let seen = Seen::default();
    let pack = Pack {
        hooks: vec![Box::new(seen.clone())],
        ..Pack::default()
    };
    let openworks = Openworks::new(&host).pack(pack).build().unwrap();
    for (email, role) in [
        (OWNER, Role::Owner),
        (MANAGER, Role::Manager),
        (MEMBER, Role::Member),
        (ADA, Role::Viewer),
    ] {
        openworks
            .set_member(Id("host".to_owned()), host.org.clone(), email, role)
            .unwrap();
        assert_eq!(notifications(&openworks, email).0, 0, "{email}");
    }

    let second = assigned_and_clashing(&openworks, &seen);
    let asked = waiting_and_mentioned(&openworks, &seen);
    resolved(&openworks, &asked, &second);
    double_booked(&openworks);
    read(&openworks);
    let link = format!("/approvals/{asked}");
    ok(&openworks, "/jobs/reschedule", OWNER, "j1\t1\n2026-01-05\n2026-01-10");

    assert!(links(&openworks, OWNER, "decided").is_empty());
    assert!(links(&openworks, MANAGER, "waiting").contains(&link));
    assert!(!links(&openworks, OWNER, "waiting").contains(&link));
    agree(&openworks);
}

fn assigned_and_clashing(openworks: &Openworks<&Signed>, seen: &Seen) -> String {
    let first = ok(openworks, "/seats/save", OWNER, "\nj1\nLead\nada\n");
    assert_eq!(
        links(openworks, ADA, "assigned"),
        BTreeSet::from(["/jobs/j1".to_owned()])
    );
    assert_eq!(
        recipients(seen, "/jobs/j1"),
        ["person:ada@o.test assigned"],
        "the pack's after_commit sees the item's change and its recipient"
    );
    assert_eq!(recipients(seen, "/reports/r1"), Vec::<String>::new());
    let today = ok(openworks, "/today/get", OWNER, "2026-01-01\n2026-12-31");
    assert!(!today.contains("r1"), "{today}");
    agree(openworks);

    let second = ok(openworks, "/seats/save", OWNER, "\nj2\nLead\nada\n");
    ok(openworks, "/seats/set-days", OWNER, &format!("{first}\n2026-01-07"));
    ok(openworks, "/seats/set-days", OWNER, &format!("{second}\n2026-01-07"));
    let both = BTreeSet::from(["/jobs/j1".to_owned(), "/jobs/j2".to_owned()]);
    assert_eq!(links(openworks, OWNER, "clash"), both);
    assert_eq!(links(openworks, MANAGER, "clash"), both);
    assert!(links(openworks, MEMBER, "clash").is_empty());
    assert!(links(openworks, ADA, "clash").is_empty());
    second
}

fn waiting_and_mentioned(openworks: &Openworks<&Signed>, seen: &Seen) -> String {
    ok(openworks, "/approvals/save-kind", OWNER, "handover approve");
    let asked = ok(
        openworks,
        "/approvals/request",
        OWNER,
        "handover j1\nplease look, @Member@o.test",
    );
    assert_eq!(
        recipients(seen, &format!("/approvals/{asked}")),
        ["person:manager@o.test waiting", "person:member@o.test mentioned"],
        "the requester is never waited on"
    );
    agree(openworks);

    let before = notifications(openworks, OWNER).1.len();
    let refused = openworks.handle(&Request {
        path: "/approvals/request".to_owned(),
        credential: OWNER.to_owned(),
        idempotency_key: Some("refused".to_owned()),
        body: "handover j2\nrefuse".to_owned(),
    });
    assert_eq!(refused.status, 400, "{}", refused.body);
    assert_eq!(
        notifications(openworks, OWNER).1.len(),
        before,
        "a refused change leaves no item"
    );
    asked
}

fn resolved(openworks: &Openworks<&Signed>, asked: &str, second: &str) {
    ok(openworks, "/approvals/decide", MANAGER, &format!("{asked} yes"));
    ok(openworks, "/seats/set-days", OWNER, second);
    for who in [OWNER, MANAGER, MEMBER] {
        assert!(links(openworks, who, "waiting").is_empty(), "{who}");
        assert!(links(openworks, who, "clash").is_empty(), "{who}");
    }
    assert_eq!(
        links(openworks, MEMBER, "mentioned"),
        BTreeSet::from([format!("/approvals/{asked}")])
    );
    assert_eq!(
        links(openworks, OWNER, "decided"),
        BTreeSet::from([format!("/approvals/{asked}")])
    );
    agree(openworks);
}

fn clashes(openworks: &Openworks<&Signed>, who: &str) -> Vec<String> {
    let (_, items) = notifications(openworks, who);
    let mut links: Vec<String> = items
        .into_iter()
        .filter(|item| item.kind == "clash")
        .map(|item| item.link)
        .collect();
    links.sort();
    links
}

fn double_booked(openworks: &Openworks<&Signed>) {
    let mixer = ok(openworks, "/equipment/save", OWNER, "\nM1\nMixer\nmixer\nyard\n\n");
    let booked = ["j1", "j2"].map(|job| {
        let body = format!("{mixer}\n{job}\n\n2026-01-06\n2026-01-08");
        ok(openworks, "/equipment/book", OWNER, &body)
    });
    let both = ["/jobs/j1", "/jobs/j2"];
    assert_eq!(clashes(openworks, OWNER), both);
    assert_eq!(clashes(openworks, MANAGER), both);
    assert_eq!(clashes(openworks, MEMBER), Vec::<String>::new());
    assert_eq!(clashes(openworks, ADA), Vec::<String>::new());

    let moved = format!("{}\n2026-01-20\n2026-01-21", booked[1]);
    ok(openworks, "/equipment/move", OWNER, &moved);
    for who in [OWNER, MANAGER, MEMBER] {
        assert_eq!(clashes(openworks, who), Vec::<String>::new(), "{who}");
    }
}

fn read(openworks: &Openworks<&Signed>) {
    let (unread, items) = notifications(openworks, ADA);
    assert_eq!((unread, items.len()), (2, 2), "one per seat");
    let read = items[1].id.clone();
    assert_eq!(ok(openworks, "/notifications/read", ADA, &read), read);
    assert_eq!(ok(openworks, "/notifications/read", ADA, &read), read);
    let (unread, items) = notifications(openworks, ADA);
    assert_eq!(unread, 1);
    assert!(items.iter().all(|item| item.read == (item.id == read)));

    let (unread, items) = notifications(openworks, OWNER);
    assert_eq!((unread, items.len()), (1, 1), "the outcome of the owner's request");
    ok(
        openworks,
        "/approvals/request",
        MEMBER,
        "handover j2\nfor @owner@o.test",
    );
    ok(
        openworks,
        "/approvals/request",
        MEMBER,
        "handover p1\nand @owner@o.test",
    );
    let (unread, items) = notifications(openworks, OWNER);
    assert_eq!(unread, 5);
    assert!(items.windows(2).all(|pair| pair[0].at >= pair[1].at), "newest first");
    assert_eq!(ok(openworks, "/notifications/read-all", OWNER, ""), "5");
    let (unread, items) = notifications(openworks, OWNER);
    assert_eq!((unread, items.len()), (0, 5));
}
