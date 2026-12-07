#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod memory;
#[expect(dead_code, reason = "a document row is never changed")]
mod table;

use memory::{T0, ok, send};
use openworks::{Openworks, Response};
use openworks_core::{Fail, Row, Tx, Value};
use openworks_db::{attachments, document_types, jobs, orgs, required_documents, seats, worker_documents, workers};
use table::{Trail, select, text};

#[derive(Clone, Default)]
struct Store {
    types: Vec<Row>,
    documents: Vec<Row>,
    required: Vec<Row>,
    files: Vec<Row>,
    trail: Trail,
}

const JOB_DAYS: [(&str, Option<(&str, &str)>); 2] = [("j1", Some(("2026-03-14", "2026-03-18"))), ("j2", None)];

const SEATS: [[&str; 4]; 4] = [
    ["s1", "j1", "Lead", "w1"],
    ["s2", "j1", "Rigger", "w2"],
    ["s3", "j1", "Hand", ""],
    ["s4", "j2", "Lead", "w1"],
];

fn day(value: Option<&str>) -> Value {
    value.map_or(Value::Null, text)
}

impl Store {
    fn sort(&self, key: &Value) -> String {
        self.types
            .iter()
            .find(|row| row[1] == *key)
            .map_or_else(String::new, |row| format!("{:?}{key:?}", row[3]))
    }

    fn replaced(&self, id: &Value) -> Option<&Row> {
        self.documents.iter().find(|row| row[6] == *id)
    }

    fn file(&self, id: &Value) -> &Row {
        self.files.iter().find(|row| row[1] == *id).unwrap()
    }

    fn held(&self, p: &[Value]) -> Vec<Row> {
        let current = |d: &&Row| d[0] == p[0] && d[2] == p[1] && self.replaced(&d[1]).is_none();
        let mut rows: Vec<Row> = (self.documents.iter().filter(current))
            .map(|d| {
                let chain = self.documents.iter().filter(|e| e[2..4] == d[2..4]).count();
                let earlier = Value::Int(i64::try_from(chain).unwrap() - 1);
                let file = self.file(&d[4]);
                cols(&[
                    (d, &[1, 3]),
                    (file, &[3, 4]),
                    (d, &[5, 7, 8]),
                    (&vec![earlier], &[0]),
                    (d, &[9, 10]),
                ])
            })
            .collect();
        rows.sort_by_key(|row| self.sort(&row[1]));
        rows
    }

    fn earlier(&self, p: &[Value]) -> Vec<Row> {
        let mine = |o: &&Row| o[0] == p[0] && o[2..4] == p[1..3];
        let mut rows: Vec<Row> = (self.documents.iter().filter(mine))
            .filter_map(|o| {
                Some(cols(&[
                    (o, &[1]),
                    (self.file(&o[4]), &[3, 4]),
                    (o, &[5, 7, 8]),
                    (self.replaced(&o[1])?, &[7, 8]),
                    (o, &[9, 10]),
                ]))
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(format!("{:?}", row[7])));
        rows
    }
}

fn cols(parts: &[(&Row, &[usize])]) -> Row {
    parts
        .iter()
        .flat_map(|(row, at)| at.iter().map(|at| row[*at].clone()))
        .collect()
}

fn fixed(sql: &str, p: &[Value]) -> Option<Vec<Row>> {
    let mine = p[0] == text("o1");
    Some(match sql {
        jobs::GET => JOB_DAYS
            .iter()
            .filter(|(id, _)| mine && p[1] == text(id))
            .map(|(id, days)| {
                let mut row = vec![Value::Null; 14];
                row[0] = text(id);
                row[7] = day(days.map(|d| d.0));
                row[8] = day(days.map(|d| d.1));
                row
            })
            .collect(),
        orgs::UTC_OFFSET => vec![vec![Value::Int(7 * 60)]],
        workers::GET if mine && (p[1] == text("w1") || p[1] == text("w2")) => vec![vec![p[1].clone()]],
        seats::LIST => SEATS
            .iter()
            .filter(|seat| mine && p[1] == text(seat[1]))
            .map(|seat| {
                let worker = if seat[3].is_empty() { Value::Null } else { text(seat[3]) };
                vec![text(seat[0]), text(seat[1]), text(seat[2]), worker, Value::Null]
            })
            .collect(),
        _ => return None,
    })
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self.trail.run(sql, p).or_else(|| fixed(sql, p)) {
            return Ok(rows);
        }
        Ok(match sql {
            document_types::SAVE => {
                self.types.retain(|row| row[..2] != p[..2]);
                self.types.push(p.to_vec());
                Vec::new()
            }
            document_types::GET => select(&self.types, |row| row[..2] == p[..2]),
            document_types::LIST => select(&self.types, |row| row[0] == p[0]),
            required_documents::CLEAR => {
                self.required.retain(|row| row[..2] != p[..2]);
                Vec::new()
            }
            required_documents::ADD => {
                self.required.push(p.to_vec());
                Vec::new()
            }
            required_documents::LIST => {
                let mut rows = select(&self.required, |row| row[..2] == p[..2]);
                rows.sort_by_key(|row| self.sort(&row[2]));
                rows.into_iter().map(|row| row[1..].to_vec()).collect()
            }
            attachments::ADD => {
                self.files.push(p.to_vec());
                Vec::new()
            }
            worker_documents::ADD => {
                self.documents.push(p.to_vec());
                Vec::new()
            }
            worker_documents::CURRENT => {
                select(&self.documents, |d| d[..2] == p[..2] && self.replaced(&d[1]).is_none())
                    .into_iter()
                    .map(|d| d[..3].to_vec())
                    .collect()
            }
            worker_documents::FILE => select(&self.documents, |d| d[..2] == p[..2])
                .into_iter()
                .map(|d| vec![d[3].clone()])
                .collect(),
            worker_documents::NUMBER => select(&self.documents, |d| d[..2] == p[..2])
                .into_iter()
                .map(|d| vec![d[8].clone()])
                .collect(),
            worker_documents::HOLDS => select(&self.documents, |d| d[0] == p[0] && d[2..4] == p[1..3]),
            worker_documents::HELD => self.held(p),
            worker_documents::EARLIER => self.earlier(p),
            _ => Vec::new(),
        })
    }
}

type TestHost = memory::TestHost<Store>;

const DAY: i64 = 24 * 60 * 60 * 1000;

const MARCH_9_UTC: i64 = 1_773_014_400_000;

fn setup(openworks: &Openworks<&TestHost>) {
    for (path, who, body) in [
        ("type-save", "owner", "first_aid\nFirst aid\n1"),
        ("type-save", "owner", "rigging\nRigging\n2"),
        ("require", "manager", "j1\n\tfirst_aid\nRigger\trigging"),
        ("require", "manager", "j2\n\tfirst_aid"),
    ] {
        ok(send(openworks, &format!("/documents/{path}"), who, body));
    }
}

fn refused(answer: &Response, status: u16, why: &str) {
    assert_eq!(
        (answer.status, answer.body.contains(why)),
        (status, true),
        "{}",
        answer.body
    );
}

#[test]
fn replace_links_the_new_document_to_the_old_and_earlier_versions_show_who_replaced_it_and_when() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);

    let old = ok(post(
        "upload",
        "manager",
        "w1\nfirst_aid\n2027-03-10\n\n\ncard.pdf\nthe old card",
    ));
    host.set_clock(DAY);
    let new = ok(post(
        "replace",
        "owner",
        &format!("{old}\n2029-03-10\n\n\ncard-2027.pdf\nthe new card"),
    ));

    let rows = host.store().documents.clone();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1][1..4], [text(&new), text("w1"), text("first_aid")]);
    assert_eq!(rows[1][6], text(&old));
    let earlier = format!(
        r#"[{{"id":"{old}","name":"card.pdf","size":12,"expires_on":"2027-03-10","added_by":"manager","added_at":{T0},"replaced_by":"owner","replaced_at":{},"number":null,"issued_on":null,"ext":{{}}}}]"#,
        T0 + DAY
    );
    assert_eq!(ok(post("earlier", "viewer", "w1\nfirst_aid")), earlier);
    assert_eq!(ok(post("file", "viewer", &old)), "the old card");
    assert_eq!(ok(post("file", "viewer", &new)), "the new card");
    let held = ok(post("held", "viewer", "w1"));
    let current =
        format!(r#""id":"{new}","worker_id":"w1","type":"first_aid","standing":"valid","name":"card-2027.pdf""#);
    assert!(held.contains(&current) && held.contains(r#""earlier":1"#), "{held}");

    refused(
        &post("replace", "owner", &format!("{old}\n\n\n\nother.pdf\nx")),
        400,
        "not the current document",
    );
    refused(
        &post("upload", "owner", "w1\nfirst_aid\n\n\n\nother.pdf\nx"),
        400,
        "replace it instead",
    );
    for (path, body, status) in [
        ("replace", "nothing\n\n\n\nx.pdf\nx", 404),
        ("upload", "w9\nfirst_aid\n\n\n\nx.pdf\nx", 404),
        ("upload", "w2\nnot_a_type\n\n\n\nx.pdf\nx", 404),
        ("upload", "w2\nfirst_aid\n10 March\n\n\nx.pdf\nx", 400),
        ("upload", "w2\nfirst_aid\n\n\n\n\nx", 400),
        ("file", "nothing", 404),
    ] {
        assert_eq!(post(path, "owner", body).status, status, "{path} {body}");
    }
    assert_eq!(host.store().documents.len(), 2);
}

#[test]
fn a_member_without_the_documents_right_may_view_but_not_upload_or_replace_and_one_given_it_may() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);
    let id = ok(post("upload", "manager", "w1\nfirst_aid\n\n\n\ncard.pdf\nthe card"));
    let writes = |who: &str, flag: &str| {
        for (path, body) in [("held", "w1"), ("crew", "j1")] {
            assert!(
                ok(post(path, who, body)).starts_with(&format!(r#"{{"may_write":{flag},"#)),
                "{who} {path}"
            );
        }
    };

    for who in ["member", "viewer"] {
        refused(
            &post("upload", who, "w2\nfirst_aid\n\n\n\ncard.pdf\nx"),
            403,
            "needs documents",
        );
        refused(
            &post("replace", who, &format!("{id}\n\n\n\ncard.pdf\nx")),
            403,
            "needs documents",
        );
        writes(who, "0");
        assert_eq!(ok(post("file", who, &id)), "the card", "{who}");
    }
    assert_eq!(host.store().documents.len(), 1);
    for who in ["owner", "manager", "member:documents"] {
        writes(who, "1");
    }
    ok(post("upload", "member:documents", "w2\nfirst_aid\n\n\n\ncard.pdf\nx"));
    assert_eq!(host.store().documents.len(), 2);
}

#[test]
fn an_expired_document_makes_its_seat_not_valid_from_its_expiry_day_on_in_the_company_s_time_zone() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);
    ok(post("upload", "owner", "w1\nfirst_aid\n2026-03-10\n\n\ncard.pdf\nx"));
    let seat = |chip: &str| format!(r#"{{"id":"s4","worker_id":"w1","title":"Lead","chip":"{chip}","ext":{{}}}}"#);
    let seven_hours = 7 * 60 * 60 * 1000;

    host.set_clock(MARCH_9_UTC + 24 * 60 * 60 * 1000 - seven_hours - 1 - T0);
    let before = ok(post("crew", "viewer", "j2"));
    let days = r#""starts_on":"2026-03-09","ends_on":"2026-03-09","utc_offset":"+07:00""#;
    assert!(before.contains(days) && before.contains(&seat("valid")), "{before}");
    host.set_clock(MARCH_9_UTC + 24 * 60 * 60 * 1000 - seven_hours - T0);
    let on = ok(post("crew", "viewer", "j2"));
    let expired = r#""id":"s4/first_aid","seat_id":"s4","type":"first_aid","standing":"expired""#;
    assert!(on.contains(&seat("not_valid")) && on.contains(expired), "{on}");
    assert!(ok(post("held", "viewer", "w1")).contains(r#""standing":"expired""#));
}

#[test]
fn the_crew_read_judges_each_required_type_on_the_job_s_days() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);
    assert_eq!(ok(post("required", "viewer", "j1")), "\tfirst_aid\nRigger\trigging");
    host.set_clock(MARCH_9_UTC - T0);
    ok(post("upload", "owner", "w1\nfirst_aid\n2026-03-16\n\n\na.pdf\nx"));
    let short = ok(post("upload", "owner", "w2\nfirst_aid\n2026-03-14\n\n\nb.pdf\nx"));

    let crew = ok(post("crew", "viewer", "j1"));
    let head = r#"{"may_write":0,"starts_on":"2026-03-14","ends_on":"2026-03-18","utc_offset":"+07:00","seats":[{"id":"s1","worker_id":"w1","title":"Lead","chip":"expiring","ext":{}},{"id":"s2","worker_id":"w2","title":"Rigger","chip":"not_valid","ext":{}}]"#;
    assert!(crew.starts_with(head), "{crew}");
    for (seat, key, standing) in [
        ("s1", "first_aid", "during"),
        ("s2", "first_aid", "before"),
        ("s2", "rigging", "missing"),
    ] {
        let need = format!(r#""id":"{seat}/{key}","seat_id":"{seat}","type":"{key}","standing":"{standing}""#);
        assert!(crew.contains(&need), "{need} {crew}");
    }
    assert!(!crew.contains("s1/rigging") && !crew.contains("s3"), "{crew}");

    ok(post("upload", "owner", "w2\nrigging\n\n\n\nc.pdf\nx"));
    ok(post("replace", "owner", &format!("{short}\n2026-03-19\n\n\nb2.pdf\nx")));
    let renewed = ok(post("crew", "viewer", "j1"));
    assert!(
        renewed.contains(r#""id":"s2","worker_id":"w2","title":"Rigger","chip":"valid""#),
        "{renewed}"
    );
}

#[test]
fn each_version_keeps_its_number_and_issue_date_and_reads_show_the_number_masked_but_to_the_documents_right() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);
    let old = ok(post(
        "upload",
        "manager",
        "w1\nfirst_aid\n2027-03-10\nAB-1234567\n2024-03-11\ncard.pdf\nold",
    ));
    host.set_clock(DAY);
    let new = ok(post(
        "replace",
        "manager",
        &format!("{old}\n2029-03-10\nXY-99887766\n2026-03-01\nnew.pdf\nnew"),
    ));

    let rows = host.store().documents.clone();
    assert_eq!(rows[0][9..], [text("AB-1234567"), text("2024-03-11")]);
    assert_eq!(rows[1][9..], [text("XY-99887766"), text("2026-03-01")]);
    for (path, body, shown) in [
        ("held", "w1", r#""number":"••••7766","issued_on":"2026-03-01""#),
        (
            "earlier",
            "w1\nfirst_aid",
            r#""number":"••••4567","issued_on":"2024-03-11""#,
        ),
        ("crew", "j1", r#""number":"••••7766","issued_on":"2026-03-01""#),
    ] {
        let read = ok(post(path, "owner", body));
        assert!(
            read.contains(shown) && !read.contains("XY-") && !read.contains("AB-"),
            "{read}"
        );
    }

    for who in ["owner", "manager", "member:documents"] {
        assert_eq!(ok(post("number", who, &new)), "XY-99887766", "{who}");
        assert_eq!(ok(post("number", who, &old)), "AB-1234567", "{who}");
    }
    for who in ["member", "viewer"] {
        refused(&post("number", who, &new), 403, "needs documents");
    }

    ok(post("upload", "owner", "w2\nrigging\n\n1234\n\nc.pdf\nx"));
    assert!(ok(post("held", "owner", "w2")).contains(r#""number":"••••","issued_on":null"#));

    for (path, body) in [
        (
            "upload",
            "w2\nfirst_aid\n2027-01-01\nN-1\n2027-01-02\nx.pdf\nx".to_owned(),
        ),
        ("replace", format!("{new}\n2026-02-28\n\n2026-03-01\nx.pdf\nx")),
    ] {
        refused(&post(path, "owner", &body), 400, "cannot expire before it");
    }
    assert_eq!(
        post("upload", "owner", "w2\nfirst_aid\n\n\n1 March\nx.pdf\nx").status,
        400
    );
    let same_day = "w2\nfirst_aid\n2027-01-02\n\n2027-01-02\nx.pdf\nx";
    ok(post("upload", "owner", same_day));
    assert_eq!(host.store().documents.len(), 4);
}
