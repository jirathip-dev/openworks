#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod memory;
mod pdf;
mod table;

use memory::{T0, ok, send};
use openworks::{Openworks, Request, Response};
use openworks_core::{Fail, Letterhead, Row, Tx, Value};
use openworks_db::{
    attachments, clients, document_types, jobs, orgs, projects, required_documents, seats, sites, worker_documents,
    workers,
};
use pdf::pdf;
use table::{Trail, change, select, text};

#[derive(Clone, Default)]
struct Store {
    types: Vec<Row>,
    documents: Vec<Row>,
    required: Vec<Row>,
    files: Vec<Row>,
    sat: Vec<(Value, Value)>,
    trail: Trail,
}

const JOB_DAYS: [(&str, Option<(&str, &str)>); 4] = [
    ("j1", Some(("2026-03-14", "2026-03-18"))),
    ("j2", None),
    ("j3", Some(("2026-03-16", "2026-03-20"))),
    ("j4", Some(("2026-03-23", "2026-03-27"))),
];

const SEATS: [[&str; 4]; 9] = [
    ["s1", "j1", "Lead", "w1"],
    ["s2", "j1", "Rigger", "w2"],
    ["s3", "j1", "Hand", ""],
    ["s4", "j2", "Lead", "w1"],
    ["s5", "j3", "Lead", "w3"],
    ["s6", "j4", "Hand", "w5"],
    ["s7", "j4", "Hand", "w6"],
    ["s8", "j4", "Hand", "w7"],
    ["s9", "j4", "Lead", "w3"],
];

const WORKERS: [(&str, &str, i64); 7] = [
    ("w1", "Ana Silva", 1),
    ("w2", "Ben Okafor", 1),
    ("w3", "Lena Kovac", 1),
    ("w4", "Sam Ito", 0),
    ("w5", "Marco Bianchi", 1),
    ("w6", "Priya Nair", 1),
    ("w7", "Tomás Reyes", 1),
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

    fn file(&self, id: &Value) -> Row {
        if *id == Value::Null {
            return vec![Value::Null; 5];
        }
        self.files.iter().find(|row| row[1] == *id).unwrap().clone()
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
                    (&file, &[3, 4]),
                    (d, &[5, 7, 8]),
                    (&vec![earlier], &[0]),
                    (d, &[9, 10, 11]),
                ])
            })
            .collect();
        rows.sort_by_key(|row| self.sort(&row[1]));
        rows
    }

    fn seats(&self) -> Vec<Row> {
        SEATS
            .iter()
            .map(|seat| {
                let worker = if seat[3].is_empty() { Value::Null } else { text(seat[3]) };
                let worker = (self.sat.iter().rev())
                    .find(|(id, _)| *id == text(seat[0]))
                    .map_or(worker, |(_, worker)| worker.clone());
                vec![text(seat[0]), text(seat[1]), text(seat[2]), worker, Value::Null]
            })
            .collect()
    }

    fn seated(&mut self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        Some(match sql {
            seats::LIST => (self.seats().into_iter())
                .filter(|seat| p[0] == text("o1") && seat[1] == p[1])
                .collect(),
            seats::GET => (self.seats().into_iter())
                .filter(|seat| p[0] == text("o1") && seat[0] == p[1])
                .collect(),
            seats::SAVE => {
                self.sat.push((p[1].clone(), p[4].clone()));
                vec![vec![p[1].clone()]]
            }
            seats::ELSEWHERE => self.elsewhere(p),
            _ => return None,
        })
    }

    fn elsewhere(&self, p: &[Value]) -> Vec<Row> {
        (self.seats().into_iter())
            .filter(|seat| seat[1] != p[1] && seat[3] != Value::Null)
            .filter_map(|seat| {
                let (job, days) = JOB_DAYS.iter().find(|(id, _)| seat[1] == text(id))?;
                let (start, end) = (*days)?;
                (start <= on(&p[3]) && end >= on(&p[2]))
                    .then(|| vec![seat[3].clone(), text(job), text(start), text(end)])
            })
            .collect()
    }

    fn earlier(&self, p: &[Value]) -> Vec<Row> {
        let mine = |o: &&Row| o[0] == p[0] && o[2..4] == p[1..3];
        let mut rows: Vec<Row> = (self.documents.iter().filter(mine))
            .filter_map(|o| {
                Some(cols(&[
                    (o, &[1]),
                    (&self.file(&o[4]), &[3, 4]),
                    (o, &[5, 7, 8]),
                    (self.replaced(&o[1])?, &[7, 8]),
                    (o, &[9, 10, 11]),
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

fn on(value: &Value) -> &str {
    match value {
        Value::Text(day) => day,
        _ => "",
    }
}

fn job_row(id: &str, days: Option<(&str, &str)>) -> Row {
    let mut row = vec![Value::Null; 14];
    row[0] = text(id);
    row[1] = text("p1");
    row[2] = text("J-2026-1");
    row[7] = day(days.map(|d| d.0));
    row[8] = day(days.map(|d| d.1));
    row
}

fn fixed(sql: &str, p: &[Value]) -> Option<Vec<Row>> {
    let mine = p[0] == text("o1");
    Some(match sql {
        jobs::GET => JOB_DAYS
            .iter()
            .filter(|(id, _)| mine && p[1] == text(id))
            .map(|(id, days)| job_row(id, *days))
            .collect(),
        jobs::BOARD => JOB_DAYS
            .iter()
            .filter(|(_, days)| mine && days.is_some_and(|(start, end)| start <= on(&p[2]) && end >= on(&p[1])))
            .map(|(id, days)| job_row(id, *days))
            .collect(),
        orgs::UTC_OFFSET => vec![vec![Value::Int(7 * 60)]],
        workers::GET if mine => WORKERS
            .iter()
            .filter(|(id, ..)| p[1] == text(id))
            .map(|(id, name, _)| vec![text(id), text(name)])
            .collect(),
        projects::GET => vec![vec![text("p1"), text("Harbour depot refit"), text("c1"), text("s1")]],
        clients::GET => vec![vec![text("c1"), text("Harbour Logistics Co.")]],
        sites::GET => vec![vec![text("s1"), text("c1"), text("Bay 4")]],
        orgs::LETTERHEAD => vec![vec![text("First org"), Value::Null, Value::Null, Value::Null]],
        workers::LIST if mine => WORKERS
            .iter()
            .map(|(id, name, active)| {
                let team = text(&format!("crew-{id}"));
                vec![
                    text(id),
                    text(name),
                    Value::Null,
                    team,
                    Value::Null,
                    Value::Null,
                    Value::Int(*active),
                ]
            })
            .collect(),
        _ => return None,
    })
}

impl Store {
    fn imports(&mut self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        Some(match sql {
            worker_documents::IMPORT => {
                if !self.documents.iter().any(|d| d[0] == p[0] && d[12] == p[12]) {
                    self.documents.push(p.to_vec());
                }
                Vec::new()
            }
            worker_documents::SOURCE => (self.documents.iter())
                .filter(|d| d[0] == p[0] && d[12] == p[1])
                .map(|d| {
                    let replaced = Value::Int(i64::from(self.replaced(&d[1]).is_some()));
                    vec![d[1].clone(), d[2].clone(), d[3].clone(), replaced]
                })
                .collect(),
            attachments::FIND => select(&self.files, |row| row[..2] == p[..2]),
            _ => return None,
        })
    }
}

impl Store {
    fn typed(&mut self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        Some(match sql {
            document_types::SAVE => {
                let kept = self.types.iter().find(|row| row[..2] == p[..2]);
                let retired = kept.map_or(Value::Null, |row| row[4].clone());
                self.types.retain(|row| row[..2] != p[..2]);
                self.types.push([p, &[retired]].concat());
                Vec::new()
            }
            document_types::RETIRE => change(
                &mut self.types,
                |row| row[..2] == p[..2],
                |row| {
                    if row[4] == Value::Null {
                        row[4] = p[2].clone();
                    }
                },
            ),
            document_types::RESTORE => change(&mut self.types, |row| row[..2] == p[..2], |row| row[4] = Value::Null),
            document_types::GET => select(&self.types, |row| row[..2] == p[..2]),
            document_types::LIST => select(&self.types, |row| row[0] == p[0]),
            _ => return None,
        })
    }
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        let rows = self.trail.run(sql, p).or_else(|| fixed(sql, p));
        let rows = rows.or_else(|| self.imports(sql, p)).or_else(|| self.seated(sql, p));
        if let Some(rows) = rows.or_else(|| self.typed(sql, p)) {
            return Ok(rows);
        }
        Ok(match sql {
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
                self.documents.push([p, &[Value::Null, Value::Null]].concat());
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
        r#"[{{"id":"{old}","name":"card.pdf","size":12,"expires_on":"2027-03-10","added_by":"manager","added_at":{T0},"replaced_by":"owner","replaced_at":{},"number":null,"issued_on":null,"link":null,"ext":{{}}}}]"#,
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

fn object<'a>(pdf: &'a str, id: &str) -> &'a str {
    let head = format!("\n{id} 0 obj\n");
    let start = pdf.find(&head).unwrap() + head.len();
    &pdf[start..start + pdf[start..].find("endobj").unwrap()]
}

fn reference<'a>(dict: &'a str, key: &str) -> Option<&'a str> {
    let key = format!("/{key} ");
    let at = dict.find(&key)? + key.len();
    dict[at..].split(' ').next()
}

fn pages(pdf: &str) -> Vec<&str> {
    let kids = &pdf[pdf.find("/Type/Pages/Count ").unwrap()..];
    let kids = &kids[kids.find("/Kids[").unwrap() + 6..];
    let kids = &kids[..kids.find(']').unwrap()];
    kids.split(" 0 R").map(str::trim).filter(|id| !id.is_empty()).collect()
}

fn bookmarks(pdf: &str) -> Vec<(usize, String, usize)> {
    let pages = pages(pdf);
    let catalog = &pdf[pdf.find("/Type/Catalog").unwrap()..];
    let root = object(pdf, reference(catalog, "Outlines").unwrap());
    let mut found = Vec::new();
    let mut walk = vec![(reference(root, "First"), 0)];
    while let Some((next, depth)) = walk.pop() {
        let Some(id) = next else {
            continue;
        };
        let entry = object(pdf, id);
        let title = &entry[entry.find("/Title(").unwrap() + 7..];
        let target = object(pdf, reference(entry, "Dest").unwrap());
        let page = target.trim_start_matches('[').split(' ').next().unwrap();
        let at = pages.iter().position(|kid| *kid == page).unwrap() + 1;
        found.push((depth, title[..title.find(')').unwrap()].to_owned(), at));
        walk.push((reference(entry, "Next"), depth));
        walk.push((reference(entry, "First"), depth + 1));
    }
    found
}

fn stored(host: &TestHost, document: &str, content: Vec<u8>) {
    let row = host
        .store()
        .documents
        .iter()
        .find(|row| row[1] == text(document))
        .unwrap()
        .clone();
    let Value::Text(attachment) = &row[4] else {
        panic!("a document has a file");
    };
    host.files.0.lock().unwrap().insert(format!("o1/{attachment}"), content);
}

const SQUARE: &str = "#set page(width: 10cm, height: 10cm)\nOne\n#pagebreak()\nTwo\n#pagebreak()\nThree";

fn three_squares() -> Vec<u8> {
    let named = Letterhead {
        image: None,
        name: "Card issuer".to_owned(),
        address: Vec::new(),
    };
    openworks_core::pdf(SQUARE, "{}", &[], &named).unwrap()
}

#[test]
fn the_crew_documents_pdf_is_a_cover_then_each_person_s_divider_and_documents_with_a_bookmark_each() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);
    host.set_clock(MARCH_9_UTC - T0);
    let card = ok(post("upload", "owner", "w1\nfirst_aid\n2028-05-04\n\n\ncard.pdf\nx"));
    let photo = ok(post("upload", "owner", "w2\nfirst_aid\n2026-03-16\n\n\nphoto.png\nx"));
    let squares = three_squares();
    stored(&host, &card, squares.clone());
    stored(
        &host,
        &photo,
        include_bytes!("../../openworks-core/tests/print/logo.png").to_vec(),
    );

    let printed = pdf(post("pdf", "viewer", "j1"));
    let shown = String::from_utf8_lossy(&printed);

    assert!(printed.starts_with(b"%PDF-"));
    assert_eq!(printed, pdf(post("pdf", "viewer", "j1")));
    assert!(shown.contains("Crew documents J-2026-1") && shown.contains("First org"));
    assert_eq!(
        pages(&shown).len(),
        8,
        "cover, Ana's divider, 4 card pages, Ben's divider, his photo"
    );
    assert_eq!(
        bookmarks(&shown),
        [
            (0, "Cover".to_owned(), 1),
            (0, "Ana Silva".to_owned(), 2),
            (1, "First aid".to_owned(), 3),
            (0, "Ben Okafor".to_owned(), 7),
            (1, "First aid".to_owned(), 8),
        ]
    );
    let inner = String::from_utf8_lossy(&squares);
    let square = "/MediaBox[0 0 283.46457 283.46457]";
    assert_eq!(inner.matches(square).count(), 3, "{inner}");
    assert_eq!(shown.matches(square).count(), 3, "the card's own pages, as they are");
    assert_eq!(shown.matches("/MediaBox[0 0 595.2756 841.8898]").count(), 5);
    assert_eq!(
        shown.matches("/Subtype/Image").count(),
        1,
        "the photo, placed as a page"
    );
    assert_eq!(post("pdf", "other", "j1").status, 404);
}

const TEMPLATE: &str = include_str!("../templates/crew_documents.typ");

#[test]
fn a_missing_document_is_a_missing_line_on_its_person_s_divider_and_no_page_of_its_own() {
    let data = r#"{"number": "J-1", "project": "Refit", "client": "", "site": "", "starts": "2026-03-14", "ends": "2026-03-18", "made": "", "made_by": "", "people": [{"name": "Ben Okafor", "seat": "Rigger", "chip": "not_valid", "documents": [{"type": "Rigging", "standing": "missing", "file": null, "expires": null, "link": null, "at": null}, {"type": "Licence", "standing": "valid", "file": null, "expires": null, "link": "https://records.example/licence", "at": null}, {"type": "First aid", "standing": "valid", "file": "card.pdf", "expires": null, "link": null, "at": 0}]}]}"#;
    let marked = "#show \"Missing: no document on file.\": it => [#it#metadata(none)<missing>]\n";
    let checked = "\n#context assert.eq(query(<missing>).map(found => found.location().page()), (2,))\n#context assert.eq(counter(page).final(), (6,))";
    let named = Letterhead {
        image: None,
        name: "First org".to_owned(),
        address: Vec::new(),
    };
    let files = [("card.pdf".to_owned(), three_squares())];

    openworks_core::pdf(&format!("{marked}{TEMPLATE}{checked}"), data, &files, &named).unwrap();
    let elsewhere = checked.replace("(2,)", "(3,)");
    assert!(openworks_core::pdf(&format!("{marked}{TEMPLATE}{elsewhere}"), data, &files, &named).is_err());
}

fn crewed(openworks: &Openworks<&TestHost>) {
    setup(openworks);
    for (who, body) in [("manager", "j3\n\tfirst_aid"), ("manager", "j4\n\tfirst_aid")] {
        ok(send(openworks, "/documents/require", who, body));
    }
    for body in [
        "w1\nfirst_aid\n2026-03-16",
        "w2\nfirst_aid\n2026-03-14",
        "w3\nfirst_aid\n2026-03-25",
        "w3\nrigging\n",
        "w5\nfirst_aid\n2026-03-12",
        "w7\nfirst_aid\n2026-03-16",
    ] {
        ok(send(
            openworks,
            "/documents/upload",
            "owner",
            &format!("{body}\n\n\ncard.pdf\nx"),
        ));
    }
}

#[test]
fn each_candidate_shows_the_chip_the_seat_shows_once_they_are_seated() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    host.set_clock(MARCH_9_UTC - T0);
    crewed(&openworks);

    let hand = ok(post("/documents/candidates", "viewer", "s3"));
    let head = r#"{"seat_id":"s3","title":"Hand","starts_on":"2026-03-14","ends_on":"2026-03-18","candidates":[{"id":"w3","name":"Lena Kovac","team_id":"crew-w3","chip":"valid","booked_job_id":"j3","booked_from":"2026-03-16","booked_to":"2026-03-20","ext":{}},{"id":"w5","name":"Marco Bianchi","team_id":"crew-w5","chip":"not_valid","booked_job_id":null"#;
    assert!(hand.starts_with(head), "{hand}");
    for need in [
        r#""id":"w5/first_aid","worker_id":"w5","type":"first_aid","standing":"before""#,
        r#""id":"w6/first_aid","worker_id":"w6","type":"first_aid","standing":"missing""#,
        r#""id":"w7/first_aid","worker_id":"w7","type":"first_aid","standing":"during""#,
    ] {
        assert!(hand.contains(need), "{need} {hand}");
    }
    for gone in [r#""id":"w1""#, r#""id":"w2""#, r#""id":"w4""#, "w3/rigging"] {
        assert!(!hand.contains(gone), "{gone} {hand}");
    }

    for (seat, title, picked) in [
        (
            "s3",
            "Hand",
            [
                ("w3", "valid"),
                ("w5", "not_valid"),
                ("w6", "not_valid"),
                ("w7", "expiring"),
            ]
            .as_slice(),
        ),
        (
            "s2",
            "Rigger",
            [("w3", "valid"), ("w5", "not_valid"), ("w6", "not_valid")].as_slice(),
        ),
    ] {
        let offered = ok(post("/documents/candidates", "viewer", seat));
        assert_eq!(offered.matches(r#"","name":"#).count(), picked.len(), "{offered}");
        for (worker, chip) in picked {
            let candidate = format!(r#"{{"id":"{worker}","name":"#);
            let shown = offered
                .split(&candidate)
                .nth(1)
                .and_then(|rest| rest.split(r#""chip":""#).nth(1));
            assert!(
                shown.is_some_and(|rest| rest.starts_with(&format!("{chip}\""))),
                "{worker} {chip} {offered}"
            );
            ok(post(
                "/seats/save",
                "manager",
                &format!("{seat}\nj1\n{title}\n{worker}\n"),
            ));
            let crew = ok(post("/documents/crew", "viewer", "j1"));
            let seated =
                format!(r#"{{"id":"{seat}","worker_id":"{worker}","title":"{title}","chip":"{chip}","ext":{{}}}}"#);
            assert!(crew.contains(&seated), "{seated} {crew}");
        }
    }
    assert_eq!(post("/documents/candidates", "viewer", "s99").status, 404);
}

#[test]
fn the_requirements_read_counts_each_job_s_seated_not_valid_and_expiring_seats() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |body: &str| send(&openworks, "/documents/requirements", "viewer", body);
    host.set_clock(MARCH_9_UTC - T0);
    crewed(&openworks);

    let count = |job: &str, seated: u8, not_valid: u8, expiring: u8| {
        format!(r#"{{"id":"{job}","seated":{seated},"not_valid":{not_valid},"expiring":{expiring},"ext":{{}}}}"#)
    };
    let march = [count("j1", 2, 1, 1), count("j3", 1, 0, 0), count("j4", 4, 3, 1)];
    assert_eq!(ok(post("2026-03-01\n2026-03-31")), format!("[{}]", march.join(",")));
    assert_eq!(ok(post("2026-03-21\n2026-03-31")), format!("[{}]", march[2]));
    assert_eq!(post("2026-03-31\n2026-03-01").status, 400);
}

#[test]
fn a_documents_right_holder_adds_renames_retires_and_restores_a_type_and_a_member_without_it_may_not() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);
    let types = || ok(post("types", "viewer", ""));
    let before = types();

    for (path, body) in [
        ("type-save", "height\nWorking at height\n3"),
        ("type-retire", "rigging"),
        ("type-restore", "rigging"),
    ] {
        refused(&post(path, "member", body), 403, "needs documents");
    }
    assert_eq!(types(), before);

    let holder = "member:documents";
    assert_eq!(ok(post("type-save", holder, "height\nWorking at height\n3")), "height");
    assert_eq!(
        ok(post("type-save", holder, "first_aid\nFirst aid kit\n1")),
        "first_aid"
    );
    assert_eq!(ok(post("type-retire", holder, "rigging")), "rigging");
    host.set_clock(DAY);
    ok(post("type-retire", "owner", "rigging"));
    ok(post("type-save", "owner", "rigging\nRigging gear\n2"));
    let retired = format!(r#"{{"id":"rigging","name":"Rigging gear","sort":2,"retired_at":{T0},"ext":{{}}}}"#);
    let listed = types();
    assert!(listed.contains(&retired), "{listed}");
    assert!(
        listed.contains(r#""id":"first_aid","name":"First aid kit","sort":1,"retired_at":null"#),
        "{listed}"
    );
    assert!(
        listed.contains(r#""id":"height","name":"Working at height","sort":3,"retired_at":null"#),
        "{listed}"
    );
    assert_eq!(ok(post("required", "viewer", "j1")), "\tfirst_aid\nRigger\trigging");

    assert_eq!(ok(post("type-restore", holder, "rigging")), "rigging");
    assert!(types().contains(r#""id":"rigging","name":"Rigging gear","sort":2,"retired_at":null"#));
    assert_eq!(post("type-retire", "owner", "not_a_type").status, 404);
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
    assert_eq!(rows[0][9..11], [text("AB-1234567"), text("2024-03-11")]);
    assert_eq!(rows[1][9..11], [text("XY-99887766"), text("2026-03-01")]);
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

fn import(openworks: &Openworks<&TestHost>, path: &str, body: &str) -> Response {
    openworks.handle(&Request {
        path: format!("/documents/{path}"),
        credential: "manager".to_owned(),
        idempotency_key: None,
        body: body.to_owned(),
    })
}

fn imported(host: &TestHost, source: &str) -> String {
    let documents = host.store().documents.clone();
    let Some(Value::Text(id)) = documents.iter().find(|d| d[12] == text(source)).map(|d| d[1].clone()) else {
        panic!("no document from {source}");
    };
    id
}

fn card(openworks: &Openworks<&TestHost>) -> String {
    ok(send(openworks, "/files/attach", "owner", "imports\ncard.pdf\nthe card"))
}

const LINK: &str = "https://files.example/w1/first-aid.pdf";

#[test]
fn importing_the_same_source_twice_adds_nothing_the_second_time() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    setup(&openworks);
    let card = card(&openworks);
    let body = format!(
        "src-1\tw1\tfirst_aid\t{card}\tAB-1234567\t2023-03-01\t2025-03-01\t1600000000000\t\n\
         src-2\tw1\tfirst_aid\t{LINK}\t\t\t2027-03-01\t1700000000000\tsrc-1\n\
         src-3\tw2\trigging\thttps://files.example/w2/rigging.pdf\t\t\t\t\t"
    );

    let first = ok(import(&openworks, "import", &body));
    assert_eq!(first, "first_aid\tadded 2\talready 0\nrigging\tadded 1\talready 0");
    let once = host.store().documents.clone();
    assert_eq!(once.len(), 3);

    let again = ok(import(&openworks, "import", &body));
    assert_eq!(again, "first_aid\tadded 0\talready 2\nrigging\tadded 0\talready 1");
    assert_eq!(host.store().documents, once);

    let renewed = format!("{body}\nsrc-4\tw2\trigging\thttps://files.example/w2/rigging-2.pdf\t\t\t\t\tsrc-3");
    let later = ok(import(&openworks, "import", &renewed));
    assert_eq!(later, "first_aid\tadded 0\talready 2\nrigging\tadded 1\talready 1");
    let documents = host.store().documents.clone();
    assert_eq!(
        (documents.len(), &documents[3][6]),
        (4, &text(&imported(&host, "src-3")))
    );
}

#[test]
fn an_imported_chain_of_versions_shows_as_current_plus_earlier_versions_with_its_original_dates() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    setup(&openworks);
    let card = card(&openworks);
    let (first, second, third) = (1_600_000_000_000_i64, 1_650_000_000_000_i64, 1_690_000_000_000_i64);
    let body = format!(
        "v1\tw1\tfirst_aid\t{card}\tAB-1234567\t2019-03-01\t2021-03-01\t{first}\t\n\
         v2\tw1\tfirst_aid\thttps://files.example/w1/2021.pdf\t\t\t2023-03-01\t{second}\tv1\n\
         v3\tw1\tfirst_aid\t{LINK}\tXY-99887766\t2023-02-20\t2029-03-01\t{third}\tv2"
    );
    ok(import(&openworks, "import", &body));
    let [v1, v2, v3] = ["v1", "v2", "v3"].map(|source| imported(&host, source));

    let held = ok(send(&openworks, "/documents/held", "viewer", "w1"));
    let current = format!(
        r#"{{"id":"{v3}","worker_id":"w1","type":"first_aid","standing":"valid","name":null,"size":null,"expires_on":"2029-03-01","added_by":"manager","added_at":{third},"earlier":2,"number":"••••7766","issued_on":"2023-02-20","link":"{LINK}","ext":{{}}}}"#
    );
    assert!(held.contains(&current), "{held}");
    let earlier = format!(
        r#"[{{"id":"{v2}","name":null,"size":null,"expires_on":"2023-03-01","added_by":"manager","added_at":{second},"replaced_by":"manager","replaced_at":{third},"number":null,"issued_on":null,"link":"https://files.example/w1/2021.pdf","ext":{{}}}},{{"id":"{v1}","name":"card.pdf","size":8,"expires_on":"2021-03-01","added_by":"manager","added_at":{first},"replaced_by":"manager","replaced_at":{second},"number":"••••4567","issued_on":"2019-03-01","link":null,"ext":{{}}}}]"#
    );
    assert_eq!(
        ok(send(&openworks, "/documents/earlier", "viewer", "w1\nfirst_aid")),
        earlier
    );
    assert_eq!(ok(send(&openworks, "/documents/file", "viewer", &v1)), "the card");
}

#[test]
fn a_linked_file_document_judges_valid_or_not_like_any_other_and_can_be_replaced_by_an_upload() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, &format!("/documents/{path}"), who, body);
    setup(&openworks);
    host.set_clock(MARCH_9_UTC - T0);
    let body = format!(
        "a\tw1\tfirst_aid\t{LINK}\t\t\t2026-03-16\t\t\n\
         b\tw2\tfirst_aid\thttps://files.example/w2/first-aid.pdf\t\t\t2026-03-14\t\t\n\
         c\tw2\trigging\thttps://files.example/w2/rigging.pdf\t\t\t\t\t"
    );
    ok(import(&openworks, "import", &body));
    let linked = imported(&host, "a");

    let crew = ok(post("crew", "viewer", "j1"));
    for shown in [
        r#""id":"s1","worker_id":"w1","title":"Lead","chip":"expiring""#,
        r#""id":"s2","worker_id":"w2","title":"Rigger","chip":"not_valid""#,
        r#""type":"first_aid","standing":"before""#,
        r#""type":"rigging","standing":"valid""#,
    ] {
        assert!(crew.contains(shown), "{shown} {crew}");
    }
    let during = format!(
        r#""id":"s1/first_aid","seat_id":"s1","type":"first_aid","standing":"during","document_id":"{linked}","expires_on":"2026-03-16","number":null,"issued_on":null,"link":"{LINK}""#
    );
    assert!(crew.contains(&during), "{crew}");
    let held = ok(post("held", "viewer", "w1"));
    assert!(
        held.contains(r#""name":null,"size":null"#) && held.contains(LINK),
        "{held}"
    );
    assert_eq!(post("file", "viewer", &linked).status, 404);

    let scan = ok(post(
        "replace",
        "manager",
        &format!("{linked}\n2026-03-19\n\n\nscan.pdf\nthe scan"),
    ));
    let held = ok(post("held", "viewer", "w1"));
    let current = format!(r#""id":"{scan}","worker_id":"w1","type":"first_aid","standing":"valid","name":"scan.pdf""#);
    assert!(
        held.contains(&current) && held.contains(r#""link":null"#) && !held.contains(LINK),
        "{held}"
    );
    let earlier = ok(post("earlier", "viewer", "w1\nfirst_aid"));
    assert!(
        earlier.starts_with(&format!(r#"[{{"id":"{linked}","name":null"#)) && earlier.contains(LINK),
        "{earlier}"
    );
    assert_eq!(ok(post("file", "viewer", &scan)), "the scan");
    let crew = ok(post("crew", "viewer", "j1"));
    assert!(
        crew.contains(r#""id":"s1","worker_id":"w1","title":"Lead","chip":"valid""#),
        "{crew}"
    );
}

const UNMAPPED: &str = "s4\tw9\tfirst_aid\thttps://x.example\t\t\t\t\t|no worker w9
s5\tw1\tnot_a_type\thttps://x.example\t\t\t\t\t|no document type not_a_type
s6\tw2\tfirst_aid\thttps://x.example\t\t2027-01-02\t2027-01-01\t\t|a document issued on 2027-01-02 cannot expire before it, on 2027-01-01
s7\tw2\tfirst_aid\t2027-01-01\t\t\t\t\t|no stored file or http(s) link 2027-01-01
s8\tw2\tfirst_aid\thttps://x.example\t\t\t\t\tgone|no source gone on an earlier line or copied before
s1\tw2\tfirst_aid\thttps://x.example\t\t\t\t\t|source s1 is on an earlier line
s10\tw1\tfirst_aid\thttps://x.example\t\t\t\t\t|worker w1 holds a first_aid document already: s10 must name the one it replaces
s11\tw1\tfirst_aid|an import line is source, worker, type, file, number, issued_on, expires_on, added_at and replaces
s12\tw2\tfirst_aid\thttps://x.example\t\t\t\tsoon\t|added_at is not a time in milliseconds: soon
s13\tw1\tfirst_aid\thttps://x.example\t\t\t\t\ts1|source s1 is replaced already
s14\tw2\tfirst_aid\thttps://x.example\t\t\t\t\ts1|source s1 is another worker's or type's document";

#[test]
fn a_dry_run_reports_counts_per_type_and_every_row_it_could_not_map_writing_nothing() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    setup(&openworks);
    let card = card(&openworks);
    let mapped = format!(
        "s1\tw1\tfirst_aid\t{LINK}\t\t\t\t\t\ns2\tw2\trigging\t{card}\tN-1\t\t\t\t\ns3\tw1\tfirst_aid\t{LINK}\t\t\t\t\ts1"
    );
    let rows: Vec<(&str, &str)> = UNMAPPED.lines().map(|row| row.split_once('|').unwrap()).collect();
    let body = [mapped.clone()]
        .into_iter()
        .chain(rows.iter().map(|(line, _)| (*line).to_owned()));
    let body = body.collect::<Vec<_>>().join("\n");
    let counts = "first_aid\tadded 2\talready 0\nrigging\tadded 1\talready 0";
    let lines = rows.iter().enumerate().map(|(at, (line, why))| {
        let source = line.split('\t').next().unwrap();
        format!("\nline {}\t{source}\t{why}", at + 4)
    });
    let report = format!("{counts}{}", lines.collect::<String>());
    let before = host.store().files.len();

    assert_eq!(ok(import(&openworks, "import-check", &body)), report);
    let store = host.store().clone();
    assert_eq!((store.documents.len(), store.files.len()), (0, before));
    refused(&import(&openworks, "import", &body), 400, "line 4\ts4\tno worker w9");
    assert_eq!(ok(import(&openworks, "import-check", &mapped)), counts);
    assert_eq!(host.store().documents.len(), 0);
    refused(
        &send(&openworks, "/documents/import-check", "member", &body),
        403,
        "needs documents",
    );
}
