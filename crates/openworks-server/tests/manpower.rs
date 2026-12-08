#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod signed;

use std::env;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use openworks::{Host, Openworks, Request, Response};
use openworks_core::{Extension, Fail, Id, Pack, Role, Tx, Type, Value, Who};
use openworks_server::Store;
use serde_json::Value as Json;
use signed::Signed;

const SEED: [&str; 6] = [
    "insert into works.orgs (org_id, name, created_at) values ($1, 'Works', 0)",
    "insert into works.stages (org_id, stage_key, name, kind) values ($1, 'open', 'Open', 'open')",
    "insert into works.projects (org_id, project_id, name, stage_key) values ($1, 'p1', 'Plant', 'open')",
    "insert into works.jobs (org_id, job_id, project_id, number, status) values ($1, 'j1', 'p1', 'J-1', 'open'), ($1, 'jf', 'p1', 'J-2', 'finished')",
    "insert into works.workers (org_id, worker_id, name) values ($1, 'ada', 'Ada'), ($1, 'bo', 'Bo')",
    "update works.workers set active = 0 where org_id = $1 and worker_id = 'bo'",
];

const LEAD: &str = "lead@o.test";
const APPROVER: &str = "approver@o.test";
const VIEWER: &str = "viewer@o.test";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

static KEYS: AtomicUsize = AtomicUsize::new(0);

const SEATS: &str = "select count(*) from works.seats where org_id = $1";

const HEADS: &str = "select l.line_id, l.heads from works.manpower_request_lines l where l.org_id = $1";

const LINE: Extension = Extension {
    record: "manpower_request_lines",
    key: "test",
    fields: &[("heads", Type::Int)],
    queries: &[HEADS],
    extend: heads,
};

fn heads(who: &Who, tx: &mut dyn Tx, ids: &[Id]) -> Result<Vec<(Id, Vec<Value>)>, Fail> {
    Ok(tx
        .run(HEADS, &[Value::Text(who.org.0.clone())])?
        .into_iter()
        .filter_map(|row| match <[Value; 2]>::try_from(row) {
            Ok([Value::Text(line), heads]) if ids.iter().any(|id| id.0 == line) => Some((Id(line), vec![heads])),
            _ => None,
        })
        .collect())
}

fn database_url() -> String {
    env::var("OPENWORKS_TEST_DATABASE_URL").expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to")
}

fn post(openworks: &Openworks<&Signed>, path: &str, who: &str, body: &str) -> Response {
    openworks.handle(&Request {
        path: path.to_owned(),
        credential: who.to_owned(),
        idempotency_key: Some(format!("k{}", KEYS.fetch_add(1, Ordering::SeqCst))),
        body: body.to_owned(),
    })
}

fn ok(openworks: &Openworks<&Signed>, path: &str, who: &str, body: &str) -> String {
    let answer = post(openworks, path, who, body);
    assert_eq!(answer.status, 200, "{path} as {who}: {}", answer.body);
    answer.body
}

fn json(openworks: &Openworks<&Signed>, path: &str, body: &str) -> Vec<Json> {
    let listed = ok(openworks, path, APPROVER, body);
    serde_json::from_str::<Json>(&listed)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn field(record: &Json, name: &str) -> String {
    match &record[name] {
        Json::String(text) => text.clone(),
        Json::Null => String::new(),
        other => other.to_string(),
    }
}

fn status(openworks: &Openworks<&Signed>, request: &str) -> String {
    field(&json(openworks, "/manpower/get", request)[0], "status")
}

fn seats(openworks: &Openworks<&Signed>) -> Vec<(String, String, String)> {
    let mut seats: Vec<(String, String, String)> = json(openworks, "/seats/booked", "2026-12-01\n2026-12-31")
        .iter()
        .map(|seat| (field(seat, "job_id"), field(seat, "worker_id"), field(seat, "day")))
        .collect();
    seats.sort();
    seats
}

fn titles(openworks: &Openworks<&Signed>) -> Vec<(String, String)> {
    let mut titles: Vec<(String, String)> = json(openworks, "/seats/list", "j1")
        .iter()
        .map(|seat| (field(seat, "title"), field(seat, "worker_id")))
        .collect();
    titles.sort();
    titles
}

fn pending(openworks: &Openworks<&Signed>) -> Vec<String> {
    ok(openworks, "/approvals/pending", APPROVER, "")
        .lines()
        .map(|line| line.split('\t').take(3).collect::<Vec<_>>().join(" "))
        .collect()
}

fn counted(store: &Store, org: &Id) -> i64 {
    let mut counted = 0;
    store
        .transact(&mut |tx| {
            counted = match tx.run(SEATS, &[Value::Text(org.0.clone())])?.first().map(Vec::as_slice) {
                Some([Value::Int(count)]) => *count,
                _ => -1,
            };
            Ok(())
        })
        .unwrap();
    counted
}

fn with<T>(name: &str, test: impl FnOnce(&Store, &Openworks<&Signed>, &Id) -> T) -> T {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let files = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let store = Store::connect(&database_url(), files).unwrap();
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
    let host = Signed {
        store: &store,
        org: org.clone(),
    };
    let pack = Pack {
        extensions: vec![&LINE],
        ..Pack::default()
    };
    let openworks = Openworks::new(&host).pack(pack).build().unwrap();
    for (email, role) in [(LEAD, Role::Owner), (APPROVER, Role::Manager), (VIEWER, Role::Viewer)] {
        openworks
            .set_member(Id("host".to_owned()), org.clone(), email, role)
            .unwrap();
    }
    test(&store, &openworks, &org)
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn three_heads_of_a_position_become_three_open_seats_on_approval_and_none_before() {
    with("manpower-three", |store, openworks, org| {
        let request = ok(
            openworks,
            "/manpower/save",
            LEAD,
            "\nj1\n2026-12-14\nNorth side first\n\tP\t3\t800\t",
        );
        assert_eq!(status(openworks, &request), "draft");
        let approval = ok(openworks, "/manpower/submit", LEAD, &request);
        assert_eq!(status(openworks, &request), "submitted");
        assert_eq!(
            pending(openworks),
            vec![format!("{approval} manpower_request {request}")]
        );
        assert_eq!(counted(store, org), 0);

        assert_eq!(
            ok(openworks, "/approvals/decide", APPROVER, &format!("{approval} yes")),
            format!("{approval} approved")
        );

        assert_eq!(status(openworks, &request), "approved");
        assert_eq!(titles(openworks), vec![("P".to_owned(), String::new()); 3]);
        let day = ("j1".to_owned(), String::new(), "2026-12-14".to_owned());
        assert_eq!(seats(openworks), vec![day; 3]);
        let lines = json(openworks, "/manpower/lines", &request);
        assert_eq!(
            [
                &lines[0]["title"],
                &lines[0]["heads"],
                &lines[0]["hours"],
                &lines[0]["worker_id"]
            ],
            [&Json::from("P"), &Json::from(3), &Json::from(800), &Json::Null]
        );
        assert_eq!(field(&lines[0], "seats").split(',').count(), 3);
        assert_eq!(lines[0]["ext"]["test"]["heads"], Json::from(3));
        let saved = format!("{request}\nj1\n2026-12-14\n\n\tP\t1\t800\t");
        assert_eq!(post(openworks, "/manpower/save", LEAD, &saved).status, 400);
        assert_eq!(counted(store, org), 3);
    });
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_declined_or_withdrawn_request_changes_no_seat() {
    with("manpower-declined", |store, openworks, org| {
        let body = "\nj1\n2026-12-14,2026-12-15\n\n\tP\t2\t800\t\n\tQ\t1\t400\tada";
        let declined = ok(openworks, "/manpower/save", LEAD, body);
        let asked = ok(openworks, "/manpower/submit", LEAD, &declined);
        assert_eq!(
            post(openworks, "/approvals/decide", APPROVER, &format!("{asked} no")).status,
            400
        );
        ok(
            openworks,
            "/approvals/decide",
            APPROVER,
            &format!("{asked} no\nonly one helper free"),
        );
        let got = &json(openworks, "/manpower/get", &declined)[0];
        assert_eq!(
            [field(got, "status"), field(got, "declined")],
            ["declined", "only one helper free"]
        );

        let withdrawn = ok(openworks, "/manpower/save", LEAD, body);
        let asked = ok(openworks, "/manpower/submit", LEAD, &withdrawn);
        assert_eq!(ok(openworks, "/manpower/withdraw", LEAD, &withdrawn), withdrawn);
        assert_eq!(status(openworks, &withdrawn), "withdrawn");
        assert_eq!(pending(openworks), Vec::<String>::new());
        assert_eq!(
            post(openworks, "/approvals/decide", APPROVER, &format!("{asked} yes")).status,
            404
        );
        assert_eq!(post(openworks, "/manpower/withdraw", LEAD, &withdrawn).status, 400);
        let edit = format!("{withdrawn}\nj1\n2026-12-14\n\n\tP\t2\t800\t");
        assert_eq!(post(openworks, "/manpower/save", LEAD, &edit).status, 400);

        assert_eq!(counted(store, org), 0);
        assert_eq!(seats(openworks), Vec::new());
    });
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn an_edit_to_a_submitted_request_closes_its_approval_and_asks_again() {
    with("manpower-edit", |store, openworks, org| {
        let request = ok(openworks, "/manpower/save", LEAD, "\nj1\n2026-12-14\n\n\tP\t3\t800\t");
        let first = ok(openworks, "/manpower/submit", LEAD, &request);
        let line = field(&json(openworks, "/manpower/lines", &request)[0], "id");

        let edit = format!("{request}\nj1\n2026-12-14,2026-12-15\nTwo days\n{line}\tP\t2\t800\t\n\tQ\t1\t800\tada");
        assert_eq!(ok(openworks, "/manpower/save", LEAD, &edit), request);

        assert_eq!(status(openworks, &request), "submitted");
        let [again] = &pending(openworks)[..] else {
            panic!("one pending approval");
        };
        let second = again.split(' ').next().unwrap().to_owned();
        assert_ne!(second, first);
        assert_eq!(again, &format!("{second} manpower_request {request}"));
        assert_eq!(
            post(openworks, "/approvals/decide", APPROVER, &format!("{first} yes")).status,
            404
        );
        let lines = json(openworks, "/manpower/lines", &request);
        assert_eq!(field(&lines[0], "id"), line);
        assert_eq!(field(&lines[0], "heads"), "2");
        assert_eq!(counted(store, org), 0);

        ok(
            openworks,
            "/approvals/decide",
            APPROVER,
            &format!("{second} no\nask for one"),
        );
        let declined = format!("{request}\nj1\n2026-12-14,2026-12-15\nTwo days\n{line}\tP\t1\t800\t");
        ok(openworks, "/manpower/save", LEAD, &declined);
        assert_eq!(status(openworks, &request), "submitted");
        let [third] = &pending(openworks)[..] else {
            panic!("one pending approval");
        };
        ok(
            openworks,
            "/approvals/decide",
            APPROVER,
            &format!("{} yes", third.split(' ').next().unwrap()),
        );
        assert_eq!(titles(openworks), vec![("P".to_owned(), String::new())]);
        assert_eq!(seats(openworks).len(), 2);
    });
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_named_line_is_seated_filled_under_the_seat_rule_and_the_request_s_limits_hold() {
    with("manpower-named", |store, openworks, org| {
        let request = ok(
            openworks,
            "/manpower/save",
            LEAD,
            "\nj1\n2026-12-14\n\n\tLead hand\t1\t800\tada",
        );
        let asked = ok(openworks, "/manpower/submit", LEAD, &request);
        let own = format!("{asked} yes");
        assert_eq!(
            post(openworks, "/approvals/decide", LEAD, &own).body,
            "invalid: you asked for it, so someone else decides it"
        );
        assert_eq!(post(openworks, "/approvals/decide", VIEWER, &own).status, 403);
        let held = ok(openworks, "/seats/save", APPROVER, "\nj1\nHand\nada\n");
        ok(openworks, "/seats/set-days", APPROVER, &format!("{held}\n2026-12-14"));
        let refused = post(openworks, "/approvals/decide", APPROVER, &own);
        assert_eq!(
            refused.body,
            "invalid: line Lead hand: worker ada holds another seat of the job on 2026-12-14"
        );
        assert_eq!(status(openworks, &request), "submitted");
        assert_eq!(counted(store, org), 1);
        ok(openworks, "/seats/set-days", APPROVER, &format!("{held}\n2026-12-15"));
        ok(openworks, "/approvals/decide", APPROVER, &own);
        assert!(titles(openworks).contains(&("Lead hand".to_owned(), "ada".to_owned())));

        for (body, status) in [
            ("\njf\n2026-12-14\n\n\tP\t1\t800\t", 400),
            ("\nj1\n\n\n\tP\t1\t800\t", 400),
            ("\nj1\n14 Dec\n\n\tP\t1\t800\t", 400),
            ("\nj1\n2026-12-14\n\n", 400),
            ("\nj1\n2026-12-14\n\n\t\t1\t800\t", 400),
            ("\nj1\n2026-12-14\n\n\tP\t0\t800\t", 400),
            ("\nj1\n2026-12-14\n\n\tP\t100\t800\t", 400),
            ("\nj1\n2026-12-14\n\n\tP\t1\t2401\t", 400),
            ("\nj1\n2026-12-14\n\n\tP\t2\t800\tada", 400),
            ("\nj1\n2026-12-14\n\n\tP\t1\t800\tada\n\tQ\t1\t800\tada", 400),
            ("\nj1\n2026-12-14\n\n\tP\t1\t800\tbo", 400),
            ("\nj1\n2026-12-14\n\n\tP\t1\t800\tnobody", 404),
            ("\nj1\n2026-12-14\n\n\tP\t1\t800\t", 403),
        ] {
            let who = if status == 403 { VIEWER } else { LEAD };
            assert_eq!(post(openworks, "/manpower/save", who, body).status, status, "{body}");
        }
        let draft = ok(openworks, "/manpower/save", LEAD, "\nj1\n2026-12-14\n\n\tP\t1\t800\t");
        let by_hand = format!("manpower_request {draft} p1\nasked by hand");
        assert_eq!(post(openworks, "/approvals/request", LEAD, &by_hand).status, 400);
        assert_eq!(ok(openworks, "/manpower/discard", LEAD, &draft), draft);
        assert_eq!(post(openworks, "/manpower/get", LEAD, &draft).status, 404);
    });
}

fn raise(openworks: &Openworks<&Signed>, on: &str, said: &str) -> String {
    ok(openworks, "/issues/raise", LEAD, &format!("{on}\n{said}"))
}

fn issues(openworks: &Openworks<&Signed>, path: &str, id: &str) -> Vec<(String, bool)> {
    json(openworks, path, id)
        .iter()
        .map(|issue| (field(issue, "body"), !field(issue, "done_at").is_empty()))
        .collect()
}

fn crew(openworks: &Openworks<&Signed>, report: &str) -> Vec<CrewRow> {
    json(openworks, "/daily-reports/crew", report)
        .iter()
        .map(|row| {
            (
                field(row, "position"),
                field(row, "planned"),
                field(row, "worked"),
                field(row, "worker_id"),
                field(row, "present"),
            )
        })
        .collect()
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_bulk_add_makes_unnamed_lines_of_one_and_naming_one_keeps_its_position_and_hours() {
    with("manpower-bulk", |_, openworks, _| {
        let request = ok(
            openworks,
            "/manpower/save",
            LEAD,
            "\nj1\n2026-12-14\n\n\tLead hand\t1\t800\t",
        );
        let added = ok(openworks, "/manpower/add-lines", LEAD, &format!("{request}\n5\tP\t800"));
        assert_eq!(added.lines().count(), 5);
        let lines = json(openworks, "/manpower/lines", &request);
        let asked: Vec<[String; 4]> = lines
            .iter()
            .map(|line| ["title", "heads", "hours", "worker_id"].map(|name| field(line, name)))
            .collect();
        let unnamed = ["P", "1", "800", ""].map(str::to_owned);
        assert_eq!(asked[1..], vec![unnamed; 5][..]);
        assert_eq!(
            lines[1..].iter().map(|line| field(line, "id")).collect::<Vec<_>>(),
            added.lines().collect::<Vec<_>>()
        );

        let second = added.lines().nth(1).unwrap();
        assert_eq!(
            ok(openworks, "/manpower/name-line", LEAD, &format!("{second}\tada")).len(),
            second.len()
        );
        let line = &json(openworks, "/manpower/lines", &request)[2];
        assert_eq!(
            ["title", "heads", "hours", "worker_id"].map(|name| field(line, name)),
            ["P", "1", "800", "ada"].map(str::to_owned)
        );
        let first = added.lines().next().unwrap();
        for (body, status) in [
            (format!("{request}\n0\tP\t800"), 400),
            (format!("{request}\n100\tP\t800"), 400),
            (format!("{request}\n2\t\t800"), 400),
            (format!("{request}\n2\tP\t0"), 400),
            (format!("{request}\n2\tP"), 400),
        ] {
            assert_eq!(
                post(openworks, "/manpower/add-lines", LEAD, &body).status,
                status,
                "{body}"
            );
        }
        assert_eq!(
            post(openworks, "/manpower/name-line", LEAD, &format!("{first}\tada")).status,
            400
        );
        assert_eq!(
            post(openworks, "/manpower/name-line", LEAD, &format!("{first}\tbo")).status,
            400
        );
        assert_eq!(
            post(openworks, "/manpower/name-line", VIEWER, &format!("{first}\tada")).status,
            403
        );
    });
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_request_s_issues_show_in_its_approval_its_notification_and_the_planner() {
    with("manpower-issues", |store, openworks, org| {
        let planned =
            "update works.jobs set planned_start = '2026-12-14', planned_end = '2026-12-18' where org_id = $1";
        store
            .transact(&mut |tx| tx.run(planned, &[Value::Text(org.0.clone())]).map(drop))
            .unwrap();
        let request = ok(openworks, "/manpower/save", LEAD, "\nj1\n2026-12-14\n\n\tP\t2\t800\t");
        let crane = raise(openworks, &format!("request {request}"), "Need a crane");
        raise(openworks, &format!("request {request}"), "Short 2 riggers");
        let gate = raise(openworks, &format!("request {request}"), "Gate code");
        ok(openworks, "/issues/tick", LEAD, &format!("{gate} done"));
        ok(
            openworks,
            "/issues/edit",
            LEAD,
            &format!("{crane}\nNeed a crane on Tue 15"),
        );
        ok(openworks, "/notifications/list", APPROVER, "");
        let approval = ok(openworks, "/manpower/submit", LEAD, &request);

        let pending = ok(openworks, "/approvals/pending", APPROVER, "");
        assert_eq!(
            pending.split('\t').nth(7),
            Some("2 open issues: Need a crane on Tue 15; Short 2 riggers")
        );
        let listed = ok(openworks, "/notifications/list", APPROVER, "");
        let item = listed.lines().find(|line| line.contains(&approval)).expect(&listed);
        assert_eq!(
            item.split('\t').nth(2),
            Some(
                format!(
                    "manpower_request approval of {request}: 2 open issues: Need a crane on Tue 15; Short 2 riggers"
                )
                .as_str()
            )
        );

        on_the_planner(openworks);
        for (who, body, status) in [
            (VIEWER, format!("request {request}\nNo"), 403),
            (LEAD, format!("request {request}\n"), 400),
            (LEAD, "job j1\nNo".to_owned(), 400),
        ] {
            assert_eq!(post(openworks, "/issues/raise", who, &body).status, status, "{body}");
        }
    });
}

fn on_the_planner(openworks: &Openworks<&Signed>) {
    assert_eq!(
        issues(openworks, "/issues/open", "j1"),
        [("Need a crane on Tue 15", false), ("Short 2 riggers", false)].map(|(b, d)| (b.to_owned(), d))
    );
    let board = json(openworks, "/jobs/board", "2026-12-14\n2026-12-14");
    let job = board.iter().find(|job| field(job, "id") == "j1").unwrap();
    assert!(
        field(job, "issues").split(',').any(|issue| issue == "reported"),
        "{job}"
    );
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_report_fills_its_crew_from_the_approved_plan_and_sums_what_was_worked() {
    with("manpower-report", |_, openworks, _| {
        let request = ok(
            openworks,
            "/manpower/save",
            LEAD,
            "\nj1\n2026-12-14\n\n\tLead hand\t1\t800\tada",
        );
        ok(openworks, "/manpower/add-lines", LEAD, &format!("{request}\n2\tP\t400"));
        let approval = ok(openworks, "/manpower/submit", LEAD, &request);
        let report = ok(openworks, "/daily-reports/save", LEAD, "j1\n2026-12-14");
        assert_eq!(post(openworks, "/daily-reports/crew-fill", LEAD, &report).status, 400);
        ok(openworks, "/approvals/decide", APPROVER, &format!("{approval} yes"));

        let rows = ok(openworks, "/daily-reports/crew-fill", LEAD, &report);
        assert_eq!(post(openworks, "/daily-reports/crew-fill", LEAD, &report).status, 400);
        let filled = vec![
            row("Lead hand", "800", "800", "ada", "1"),
            row("P", "400", "400", "", "1"),
            row("P", "400", "400", "", "1"),
        ];
        assert_eq!(crew(openworks, &report), filled);
        let planned: i64 = json(openworks, "/daily-reports/planned", &report)
            .iter()
            .map(|line| line["heads"].as_i64().unwrap() * line["hours"].as_i64().unwrap())
            .sum();
        assert_eq!((planned, summed(openworks, &report, 0)), (1600, 1600));

        let [lead, second, _] = rows.lines().collect::<Vec<_>>()[..] else {
            panic!("three rows");
        };
        set(openworks, &format!("{lead}\tada\tabsent\t0"));
        set(openworks, &format!("{second}\t\tpresent\t350"));
        let added = ok(
            openworks,
            "/daily-reports/crew-add",
            LEAD,
            &format!("{report}\n2\tHelper\t600"),
        );
        assert_eq!(added.lines().count(), 2);
        assert_eq!(summed(openworks, &report, 0), 1600);
        assert_eq!(summed(openworks, &report, 1), 350 + 400 + 600 * 2);
        let after = crew(openworks, &report);
        assert_eq!(after[0], row("Lead hand", "800", "0", "ada", "0"));
        assert_eq!(after[3..], vec![row("Helper", "", "600", "", "1"); 2][..]);
        named_and_removed(openworks, &report, added.lines().next().unwrap());
    });
}

type CrewRow = (String, String, String, String, String);

fn row(position: &str, planned: &str, hours: &str, who: &str, present: &str) -> CrewRow {
    [position, planned, hours, who, present].map(str::to_owned).into()
}

fn summed(openworks: &Openworks<&Signed>, report: &str, column: usize) -> i64 {
    crew(openworks, report)
        .iter()
        .map(|row| [&row.1, &row.2][column].parse::<i64>().unwrap_or(0))
        .sum()
}

fn set(openworks: &Openworks<&Signed>, body: &str) {
    ok(openworks, "/daily-reports/crew-set", LEAD, body);
}

fn named_and_removed(openworks: &Openworks<&Signed>, report: &str, helper: &str) {
    set(openworks, &format!("{helper}\tbo\tpresent\t600"));
    assert_eq!(crew(openworks, report)[3], row("Helper", "", "600", "bo", "1"));
    for body in [
        format!("{helper}\tada\tpresent\t600"),
        format!("{helper}\t\tabsent\t600"),
        format!("{helper}\t\there\t600"),
        format!("{helper}\t\tpresent\t2401"),
    ] {
        assert_eq!(
            post(openworks, "/daily-reports/crew-set", LEAD, &body).status,
            400,
            "{body}"
        );
    }
    assert_eq!(ok(openworks, "/daily-reports/crew-remove", LEAD, helper), helper);
    assert_eq!(crew(openworks, report).len(), 4);
    let viewer = post(
        openworks,
        "/daily-reports/crew-add",
        VIEWER,
        &format!("{report}\n1\tP\t800"),
    );
    assert_eq!(viewer.status, 403);
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn a_report_lists_the_open_issues_of_its_day_s_request_and_closing_one_closes_it_everywhere() {
    with("manpower-carried", |_, openworks, _| {
        let monday = ok(
            openworks,
            "/manpower/save",
            LEAD,
            "\nj1\n2026-12-14,2026-12-15\n\n\tP\t1\t800\t",
        );
        let wednesday = ok(openworks, "/manpower/save", LEAD, "\nj1\n2026-12-16\n\n\tP\t1\t800\t");
        let crane = raise(openworks, &format!("request {monday}"), "Need a crane");
        raise(openworks, &format!("request {monday}"), "Short 2");
        let done = raise(openworks, &format!("request {monday}"), "Gate code");
        ok(openworks, "/issues/tick", LEAD, &format!("{done} done"));
        raise(openworks, &format!("request {wednesday}"), "Other day");
        ok(openworks, "/manpower/submit", LEAD, &monday);
        ok(openworks, "/manpower/submit", LEAD, &wednesday);

        let report = ok(openworks, "/daily-reports/save", LEAD, "j1\n2026-12-14");
        raise(openworks, &format!("report {report}"), "Rain");
        let open = |body: &str| (body.to_owned(), false);
        assert_eq!(
            issues(openworks, "/issues/of-report", &report),
            vec![open("Need a crane"), open("Short 2"), open("Rain")]
        );

        ok(openworks, "/issues/tick", LEAD, &format!("{crane} done {report}"));
        assert_eq!(
            issues(openworks, "/issues/of-report", &report),
            vec![("Need a crane".to_owned(), true), open("Short 2"), open("Rain")]
        );
        assert!(issues(openworks, "/issues/of-request", &monday).contains(&("Need a crane".to_owned(), true)));
        assert!(!issues(openworks, "/issues/open", "j1").contains(&open("Need a crane")));
        let tuesday = ok(openworks, "/daily-reports/save", LEAD, "j1\n2026-12-15");
        assert_eq!(issues(openworks, "/issues/of-report", &tuesday), vec![open("Short 2")]);

        let other = ok(openworks, "/daily-reports/save", LEAD, "j1\n2026-12-16");
        assert_eq!(
            post(openworks, "/issues/tick", LEAD, &format!("{crane} done nothing")).status,
            404
        );
        ok(openworks, "/issues/tick", LEAD, &format!("{crane} open"));
        assert_eq!(issues(openworks, "/issues/of-report", &other), vec![open("Other day")]);
        assert_eq!(issues(openworks, "/issues/of-report", &report)[0], open("Need a crane"));
    });
}
