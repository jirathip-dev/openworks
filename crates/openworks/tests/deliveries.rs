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
use openworks::{Openworks, Response};
use openworks_core::{Fail, Row, Tx, Value};
use openworks_db::{attachments, deliveries, jobs, orgs, sites};
use table::{Trail, change, select, text};

const MEMBERS: [&str; 2] = ["drew@o.test", "sam@o.test"];

#[derive(Clone, Default)]
struct Store {
    deliveries: Vec<Row>,
    photos: Vec<Row>,
    files: Vec<Row>,
    letterhead: Option<Row>,
    trail: Trail,
}

fn plain(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        _ => String::new(),
    }
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self.trail.run(sql, p) {
            return Ok(rows);
        }
        let known = |ids: &[&str]| p[0] == text("o1") && ids.iter().any(|id| p[1] == text(id));
        Ok(match sql {
            sites::GET if known(&["s1"]) => vec![vec![p[1].clone(), text("c1"), text("North yard")]],
            jobs::GET if known(&["j1"]) => vec![vec![p[1].clone(), text("p1"), text("J-1"), text("open")]],
            deliveries::DRIVER if known(&MEMBERS) => vec![vec![text("member")]],
            deliveries::ADD => {
                if self.deliveries.iter().any(|d| d[0] == p[0] && d[2..4] == p[2..4]) {
                    return Ok(Vec::new());
                }
                let rest = [
                    text("planned"),
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    Value::Null,
                ];
                self.deliveries.push([p, &rest].concat());
                vec![vec![p[1].clone()]]
            }
            deliveries::GET => select(&self.deliveries, |d| d[..2] == p[..2]),
            deliveries::FIND => select(&self.deliveries, |d| d[0] == p[0] && d[2..4] == p[1..3]),
            deliveries::LIST => {
                let mut rows = select(&self.deliveries, |d| d[0] == p[0] && d[2] == p[1]);
                rows.sort_by_key(|d| (plain(&d[6]), plain(&d[2])));
                rows
            }
            _ => self.written(sql, p),
        })
    }
}

impl Store {
    fn written(&mut self, sql: &str, p: &[Value]) -> Vec<Row> {
        match sql {
            deliveries::DELIVERED => change(
                &mut self.deliveries,
                |d| d[..2] == p[..2] && d[9] == text("planned"),
                |d| {
                    d[9] = text("delivered");
                    d[10] = p[2].clone();
                    d[11] = p[3].clone();
                    d[13] = p[4].clone();
                    d[14] = p[5].clone();
                },
            ),
            deliveries::NOT_DELIVERED => change(
                &mut self.deliveries,
                |d| d[..2] == p[..2] && d[9] == text("planned"),
                |d| {
                    d[9] = text("not_delivered");
                    d[12] = p[2].clone();
                    d[13] = p[3].clone();
                },
            ),
            deliveries::ADD_PHOTO => {
                self.photos.push(p.to_vec());
                Vec::new()
            }
            deliveries::FILE => select(&self.files, |f| f[..2] == p[..2])
                .into_iter()
                .map(|f| vec![f[0].clone(), f[2].clone(), f[3].clone()])
                .collect(),
            deliveries::DUE => {
                let driver = text(&format!("{}@o.test", plain(&p[1])));
                let mut rows = select(&self.deliveries, |d| {
                    d[0] == p[0]
                        && d[6] == driver
                        && d[9] == text("planned")
                        && plain(&d[7]) >= plain(&p[2])
                        && plain(&d[7]) <= plain(&p[3])
                });
                rows.sort_by_key(|d| (plain(&d[6]), plain(&d[2])));
                rows.into_iter().map(|d| vec![d[0].clone(), d[6].clone()]).collect()
            }
            attachments::ADD => {
                self.files.push(p.to_vec());
                Vec::new()
            }
            attachments::FIND => select(&self.files, |f| f[..2] == p[..2])
                .into_iter()
                .map(|f| vec![f[0].clone()])
                .collect(),
            orgs::LETTERHEAD => {
                let set = self.letterhead.clone().unwrap_or(vec![Value::Null; 3]);
                vec![[vec![text("First org")], set].concat()]
            }
            orgs::SET_LETTERHEAD => {
                self.letterhead = Some(p[1..].to_vec());
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

type TestHost = memory::TestHost<Store>;

fn planned(reference: &str, driver: &str, day: &str) -> String {
    format!("books\n{reference}\ns1\n\n{driver}\n{day}\nGravel\t3\tt\nSand bags\t20\tbag")
}

fn attach(post: impl Fn(&str, &str, &str) -> Response, name: &str) -> String {
    ok(post(
        "/files/attach",
        "drew",
        &format!("deliveries\n{name}\nIMAGE {name}"),
    ))
}

fn ready(post: impl Fn(&str, &str, &str) -> Response + Copy) -> [String; 3] {
    let id = ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-7", "drew@o.test", "2026-01-05"),
    ));
    [id, attach(post, "signature.png"), attach(post, "pallet.jpg")]
}

fn status(host: &TestHost, id: &str) -> Value {
    host.store().deliveries.iter().find(|d| d[1] == text(id)).unwrap()[9].clone()
}

#[test]
fn a_host_creates_a_delivery_by_reference_and_reads_it_back_by_that_reference() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);

    let id = ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-7", "Drew@O.test", "2026-01-05"),
    ));
    let record = format!(
        r#"{{"id":"{id}","source":"books","reference":"PO-7","site_id":"s1","job_id":null,"driver":"drew@o.test","day":"2026-01-05","lines":"Gravel\u00093\u0009t\u000aSand bags\u000920\u0009bag","status":"planned","receiver":null,"signature":null,"reason":null,"done_at":null,"proof":null,"ext":{{}}}}"#
    );
    assert_eq!(
        ok(post("/deliveries/get", "viewer", "books\nPO-7")),
        format!("[{record}]")
    );
    assert_eq!(ok(post("/deliveries/list", "viewer", "books")), format!("[{record}]"));
    assert_eq!(ok(post("/deliveries/list", "viewer", "shop")), "[]");
    assert_eq!(post("/deliveries/get", "viewer", "books\nPO-8").status, 404);
    assert_eq!(post("/deliveries/get", "other", "books\nPO-7").status, 404);
    assert_eq!(host.store().trail.audits, 1);
    assert_eq!(
        host.store().trail.events,
        vec![(
            text("deliveries.create"),
            text(&planned("PO-7", "Drew@O.test", "2026-01-05"))
        )]
    );
}

#[test]
fn a_reference_is_refused_twice_for_its_source_and_a_delivery_needs_a_place_a_member_and_a_day() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-7", "drew@o.test", "2026-01-05"),
    ));

    let twice = post(
        "/deliveries/create",
        "manager",
        &planned("PO-7", "sam@o.test", "2026-01-06"),
    );
    assert_eq!(twice.status, 400);
    assert_eq!(twice.body, "invalid: books already has a delivery PO-7");
    let shop = planned("PO-7", "drew@o.test", "2026-01-05").replacen("books", "shop", 1);
    ok(post("/deliveries/create", "owner", &shop));
    ok(post(
        "/deliveries/create",
        "owner",
        "books\nPO-9\n\nj1\nsam@o.test\n2026-01-05",
    ));

    for (who, body, status) in [
        ("owner", "books\nPO-10\n\n\ndrew@o.test\n2026-01-05", 400),
        ("owner", "books\n\ns1\n\ndrew@o.test\n2026-01-05", 400),
        ("owner", "books\nPO-10\ns9\n\ndrew@o.test\n2026-01-05", 404),
        ("owner", "books\nPO-10\n\nj9\ndrew@o.test\n2026-01-05", 404),
        ("owner", "books\nPO-10\ns1\n\nkim@o.test\n2026-01-05", 400),
        ("owner", "books\nPO-10\ns1\n\ndrew@o.test\n2026-02-30", 400),
        ("owner", "books\nPO-10\ns1\n\ndrew@o.test\n2026-01-05\nGravel 3 t", 400),
        ("viewer", &planned("PO-10", "drew@o.test", "2026-01-05"), 403),
    ] {
        let answered = post("/deliveries/create", who, body);
        assert_eq!(answered.status, status, "{body}: {}", answered.body);
    }
    assert_eq!(host.store().deliveries.len(), 3);
    assert_eq!(host.store().trail.events.len(), 3);
}

#[test]
fn a_driver_sees_their_planned_deliveries_of_the_day_on_today() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let first = ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-1", "drew@o.test", "2026-01-05"),
    ));
    let second = ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-2", "drew@o.test", "2026-01-05"),
    ));
    ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-3", "drew@o.test", "2026-01-06"),
    ));
    let sams = ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-4", "sam@o.test", "2026-01-05"),
    ));
    let day = "2026-01-05\n2026-01-05";

    assert_eq!(
        ok(post("/today/get", "drew", day)),
        format!("delivery\t{first}\t2026-01-05\ndelivery\t{second}\t2026-01-05")
    );
    assert_eq!(
        ok(post("/today/get", "sam", day)),
        format!("delivery\t{sams}\t2026-01-05")
    );
    assert_eq!(ok(post("/today/get", "kim", day)), "");

    ok(post(
        "/deliveries/not-delivered",
        "drew",
        &format!("{first}\nGate locked"),
    ));
    assert_eq!(
        ok(post("/today/get", "drew", day)),
        format!("delivery\t{second}\t2026-01-05")
    );
}

#[test]
fn delivered_needs_a_photo_the_receiver_and_their_signature() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let [id, signature, photo] = ready(post);
    let delivered = |body: &str| post("/deliveries/delivered", "drew", &format!("{id}\n{body}"));

    for body in [
        format!("Pat Lee\n{signature}"),
        format!("Pat Lee\n\n{photo}"),
        format!("\n{signature}\n{photo}"),
        format!("Pat Lee\n{signature}\nnothing"),
        format!("Pat Lee\nnothing\n{photo}"),
        format!("Pat Lee\n{signature}\n{photo}\n{photo}"),
        format!("Pat Lee\n{signature}\n{signature}"),
    ] {
        let answered = delivered(&body);
        assert_eq!(answered.status, 400, "{body}: {}", answered.body);
    }
    assert_eq!(status(&host, &id), text("planned"));
    assert_eq!(delivered("Pat Lee\nx\ny").body, "invalid: no file x",);
}

#[test]
fn delivered_stores_a_proof_pdf_and_leaves_the_delivery_read_only() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let [id, signature, photo] = ready(post);
    let delivered = |body: &str| post("/deliveries/delivered", "drew", &format!("{id}\n{body}"));

    assert_eq!(ok(delivered(&format!("Pat Lee\n{signature}\n{photo}"))), id);
    let store = host.store().clone();
    let row = store.deliveries.iter().find(|d| d[1] == text(&id)).unwrap();
    assert_eq!(
        row[9..14],
        [
            text("delivered"),
            text("Pat Lee"),
            text(&signature),
            Value::Null,
            Value::Int(T0)
        ]
    );
    assert_eq!(store.photos, vec![vec![text("o1"), text(&photo), text(&id)]]);
    let proof = store.files.last().unwrap();
    assert_eq!(row[14], proof[1]);
    assert_eq!(proof[2..4], [text(&format!("deliveries/{id}")), text("PO-7.pdf")]);

    let pdf = host.files.0.lock().unwrap()[&format!("o1/{}", plain(&proof[1]))].clone();
    assert_eq!(pdf, include_bytes!("goldens/delivery_proof.pdf"));
    assert!(holds(&pdf, "Proof of delivery PO-7"));
    assert!(holds(&pdf, "First org"));

    assert_eq!(
        delivered(&format!("Pat Lee\n{signature}\n{photo}")).body,
        format!("invalid: delivery {id} is delivered and read-only")
    );
    assert_eq!(
        post("/deliveries/not-delivered", "drew", &format!("{id}\nLate")).status,
        400
    );
    assert_eq!(status(&host, &id), text("delivered"));
    assert_eq!(
        post(
            "/deliveries/delivered",
            "viewer",
            &format!("{id}\nPat\n{signature}\n{photo}")
        )
        .status,
        403
    );
    assert_eq!(post("/deliveries/delivered", "drew", "nothing\nPat\nx\ny").status, 404);
}

#[test]
fn not_delivered_needs_a_reason_and_is_read_only_after() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let [id, signature, photo] = ready(post);

    assert_eq!(
        post("/deliveries/not-delivered", "drew", &format!("{id}\n")).body,
        "invalid: not delivered needs a reason"
    );
    assert_eq!(status(&host, &id), text("planned"));
    host.set_clock(60_000);
    assert_eq!(
        ok(post("/deliveries/not-delivered", "drew", &format!("{id}\nGate locked"))),
        id
    );
    let row = host.store().deliveries[0].clone();
    assert_eq!(
        row[9..14],
        [
            text("not_delivered"),
            Value::Null,
            Value::Null,
            text("Gate locked"),
            Value::Int(T0 + 60_000)
        ]
    );

    assert_eq!(
        post(
            "/deliveries/delivered",
            "drew",
            &format!("{id}\nPat\n{signature}\n{photo}")
        )
        .body,
        format!("invalid: delivery {id} is not_delivered and read-only")
    );
    assert_eq!(
        post("/deliveries/not-delivered", "drew", &format!("{id}\nAgain")).status,
        400
    );
    assert_eq!(host.store().deliveries[0], row);
    assert_eq!(host.store().photos, Vec::<Row>::new());
}

fn holds(pdf: &[u8], text: &str) -> bool {
    pdf.windows(text.len()).any(|window| window == text.as_bytes())
}

const LOGO: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="navy"/></svg>"#;

#[test]
fn an_owner_sets_the_letterhead_that_heads_the_proof_instead_of_the_org_name() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let [id, signature, photo] = ready(post);
    let logo = ok(post("/files/attach", "owner", &format!("letterhead\nlogo.svg\n{LOGO}")));
    let letterhead = format!("{logo}\nSiam Works Co., Ltd.\n99 Rama IV Road\n\nBangkok 10110");

    assert_eq!(post("/orgs/letterhead", "manager", &letterhead).status, 403);
    assert_eq!(
        post("/orgs/letterhead", "owner", "nothing\nSiam Works").body,
        "invalid: no file nothing"
    );
    assert!(
        post("/orgs/letterhead", "owner", &format!("{signature}\nSiam Works"))
            .body
            .starts_with("invalid: the print did not render: ")
    );
    assert_eq!(
        post("/orgs/letterhead", "owner", &format!("{logo}\n\n99 Rama IV Road")).body,
        "invalid: a letterhead needs the company's name"
    );
    assert_eq!(host.store().letterhead, None);
    assert_eq!(
        ok(post("/orgs/letterhead", "owner", &letterhead)),
        "Siam Works Co., Ltd."
    );
    assert_eq!(
        host.store().letterhead,
        Some(vec![
            text(&logo),
            text("Siam Works Co., Ltd."),
            text("99 Rama IV Road\nBangkok 10110")
        ])
    );

    ok(post(
        "/deliveries/delivered",
        "drew",
        &format!("{id}\nPat Lee\n{signature}\n{photo}"),
    ));
    let proof = plain(&host.store().files.last().unwrap()[1]);
    let pdf = host.files.0.lock().unwrap()[&format!("o1/{proof}")].clone();
    assert!(holds(&pdf, "Siam Works Co., Ltd."));
    assert!(!holds(&pdf, "First org"));
    assert_ne!(pdf, include_bytes!("goldens/delivery_proof.pdf"));

    ok(post("/orgs/letterhead", "owner", ""));
    assert_eq!(host.store().letterhead, Some(vec![Value::Null; 3]));
}

fn carried(name: &str, ids: &[String]) -> Vec<String> {
    match name {
        "source" => vec!["books".into()],
        "reference" => vec!["PO-1".into(), "PO-2".into()],
        "site_id" => vec!["s1".into()],
        "job_id" => vec![String::new()],
        "driver" => vec!["drew@o.test".into()],
        "day" => vec!["2026-01-05".into()],
        "goods" => vec!["Gravel\t3\tt".into(), "Sand bags\t20\tbag".into()],
        "delivery_id" => ids[..2].to_vec(),
        "receiver" => vec!["Pat Lee".into()],
        "signature_file" => vec![ids[2].clone()],
        "photo_file" => ids[3..].to_vec(),
        "reason" => vec!["Gate locked".into()],
        _ => panic!("the contract names {name}, which no delivery event carries"),
    }
}

fn contract_lines(contract: &str, kind: &str) -> Vec<String> {
    let entry = contract.split(&format!("\"{kind}\": {{")).nth(1).unwrap();
    let lines = entry.split("\"lines\": [").nth(1).unwrap().split(']').next().unwrap();
    lines
        .split(',')
        .map(|name| name.trim().trim_matches('"').to_owned())
        .collect()
}

#[test]
fn each_delivery_event_carries_the_payload_its_contract_names() {
    let contract = include_str!("../../../contract/events/deliveries.json");
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let delivered = ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-1", "drew@o.test", "2026-01-05"),
    ));
    let missed = ok(post(
        "/deliveries/create",
        "owner",
        &planned("PO-2", "drew@o.test", "2026-01-05"),
    ));
    let signature = attach(post, "signature.png");
    let photos = [attach(post, "pallet.jpg"), attach(post, "gate.jpg")];
    ok(post(
        "/deliveries/delivered",
        "drew",
        &format!("{delivered}\nPat Lee\n{signature}\n{}\n{}", photos[0], photos[1]),
    ));
    ok(post(
        "/deliveries/not-delivered",
        "drew",
        &format!("{missed}\nGate locked"),
    ));

    let ids = [delivered, missed, signature, photos[0].clone(), photos[1].clone()];
    let events: Vec<(Value, Value)> = host
        .store()
        .trail
        .events
        .iter()
        .filter(|(kind, _)| plain(kind).starts_with("deliveries."))
        .cloned()
        .collect();
    let kinds: Vec<String> = events.iter().map(|(kind, _)| plain(kind)).collect();
    assert_eq!(
        kinds,
        [
            "deliveries.create",
            "deliveries.create",
            "deliveries.delivered",
            "deliveries.not-delivered"
        ]
    );
    for (kind, body) in events {
        let names = contract_lines(contract, &plain(&kind));
        let body = plain(&body);
        let lines: Vec<&str> = body.split('\n').collect();
        assert!(lines.len() >= names.len(), "{kind:?}: {body}");
        for (at, line) in lines.iter().enumerate() {
            let name = names.get(at).unwrap_or_else(|| names.last().unwrap());
            assert!(
                carried(name, &ids).iter().any(|value| value == line),
                "{kind:?} line {at} is {name}: {line}"
            );
        }
    }
}
