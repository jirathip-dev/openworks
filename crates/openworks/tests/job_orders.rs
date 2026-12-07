#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod memory;

use memory::{T0, ok, send};
use openworks::{Openworks, Response};
use openworks_core::{Fail, Role, Row, Tx, Value};
use openworks_db::{AUDIT, EVENT, approvals, clients, job_orders, jobs, members, orgs, projects, rights, sites};

#[derive(Clone, Default)]
struct Store {
    orders: Vec<Row>,
    lines: Vec<Row>,
    asked: Vec<Row>,
    events: Vec<Value>,
    audits: usize,
    letterhead: Option<Row>,
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn job_row(id: &Value, person: &Value) -> Vec<Row> {
    let Value::Text(id) = id else { return Vec::new() };
    let (project, number, dates) = match id.as_str() {
        "j1" => ("p1", Some("J-2026-1"), true),
        "j2" => ("p1", Some("J-2026-2"), true),
        "no-number" => ("p1", None, true),
        "no-client" => ("p0", Some("J-2026-3"), true),
        "no-site" => ("p2", Some("J-2026-4"), true),
        "no-dates" => ("p1", Some("J-2026-5"), false),
        _ => return Vec::new(),
    };
    if *person != Value::Null && id != "j1" {
        return Vec::new();
    }
    let mut row = vec![text(id), text(project), number.map_or(Value::Null, text)];
    row.resize(7, Value::Null);
    row.extend([held("2026-01-05", dates), held("2026-01-09", dates)]);
    row.resize(14, Value::Null);
    vec![row]
}

fn held(value: &str, yes: bool) -> Value {
    if yes { text(value) } else { Value::Null }
}

fn project_row(id: &Value) -> Vec<Row> {
    let mut row = vec![id.clone(), text("Yard")];
    row.extend([held("c1", *id != text("p0")), held("s1", *id == text("p1"))]);
    row.resize(15, Value::Null);
    vec![row]
}

impl Store {
    fn order_rows(&mut self, sql: &'static str, p: &[Value]) -> Vec<Row> {
        let of_job = |row: &&Row| row[0] == p[0] && row[2] == p[1];
        match sql {
            job_orders::LIST => self.orders.iter().filter(of_job).map(|row| row[1..].to_vec()).collect(),
            job_orders::GET => self
                .orders
                .iter()
                .filter(|row| row[..2] == p[..2])
                .map(|row| row[1..].to_vec())
                .collect(),
            job_orders::DRAFT => self
                .orders
                .iter()
                .filter(of_job)
                .filter(|row| row[4] == text("draft"))
                .map(|row| vec![row[1].clone()])
                .collect(),
            job_orders::ADD => {
                let next = self.orders.iter().filter(|row| row[2] == p[2]).count() + 1;
                let mut row = p.to_vec();
                row.extend([Value::Int(i64::try_from(next).unwrap()), text("draft")]);
                row.resize(9, Value::Null);
                self.orders.push(row);
                Vec::new()
            }
            job_orders::SUPERSEDE => {
                for row in self
                    .orders
                    .iter_mut()
                    .filter(|row| row[2] == p[1] && row[4] == text("issued"))
                {
                    row[4] = text("superseded");
                }
                Vec::new()
            }
            job_orders::ISSUE => self
                .orders
                .iter_mut()
                .filter(|row| row[1] == p[1] && row[4] == text("draft"))
                .map(|row| {
                    row.splice(4..7, [text("issued"), p[2].clone(), p[3].clone()]);
                    vec![p[1].clone()]
                })
                .collect(),
            job_orders::RECEIVE => self
                .orders
                .iter_mut()
                .filter(|row| row[1] == p[1] && row[4] == text("issued"))
                .map(|row| {
                    if row[7] == Value::Null {
                        row.splice(7..9, [p[2].clone(), p[3].clone()]);
                    }
                    vec![p[1].clone()]
                })
                .collect(),
            _ => self.line_rows(sql, p),
        }
    }

    fn line_rows(&mut self, sql: &'static str, p: &[Value]) -> Vec<Row> {
        match sql {
            job_orders::LINES => self
                .lines
                .iter()
                .filter(|line| line[..2] == p[..2])
                .map(|line| vec![line[3].clone()])
                .collect(),
            job_orders::CLEAR => {
                self.lines.retain(|line| line[..2] != p[..2]);
                Vec::new()
            }
            job_orders::ADD_LINE => {
                self.lines.push(p.to_vec());
                Vec::new()
            }
            clients::GET => vec![vec![p[1].clone(), text("Acme Builders")]],
            sites::GET => vec![vec![p[1].clone(), text("c1"), text("North Yard")]],
            members::NAME if p[1] == text("member:plan") => vec![vec![text("Pat Planner")]],
            members::NAME => vec![vec![Value::Null]],
            orgs::LETTERHEAD => {
                let set = self.letterhead.clone().unwrap_or(vec![Value::Null; 3]);
                vec![[vec![text("First org")], set].concat()]
            }
            orgs::SET_LETTERHEAD => {
                self.letterhead = Some(p[1..].to_vec());
                Vec::new()
            }
            approvals::REQUEST => {
                self.asked.push(p.to_vec());
                vec![vec![p[1].clone()]]
            }
            _ => Vec::new(),
        }
    }

    fn draft(&mut self, id: &str, job: &str, lines: &[&str]) {
        let mut row = vec![text("o1"), text(id), text(job), Value::Int(1), text("draft")];
        row.resize(9, Value::Null);
        self.orders.push(row);
        for (at, line) in (1..).zip(lines) {
            self.lines.push(vec![text("o1"), text(id), Value::Int(at), text(line)]);
        }
    }
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        Ok(match sql {
            members::FIND => {
                let Value::Text(person) = &p[1] else {
                    return Ok(Vec::new());
                };
                let role = Role::named(person.split(':').next().unwrap_or_default());
                role.map_or_else(Vec::new, |role| vec![vec![text(role.name())]])
            }
            rights::GIVEN if p[1] == text("member:plan") => vec![vec![text("plan")]],
            AUDIT => {
                self.audits += 1;
                Vec::new()
            }
            EVENT => {
                self.events.push(p[2].clone());
                Vec::new()
            }
            jobs::GET => job_row(&p[1], &p[2]),
            projects::GET => project_row(&p[1]),
            _ => self.order_rows(sql, p),
        })
    }
}

type TestHost = memory::TestHost<Store>;

fn answer(openworks: &Openworks<&TestHost>, path: &str, credential: &str, body: &str) -> (u16, String) {
    let response = send(openworks, path, credential, body);
    (response.status, response.body)
}

#[test]
fn a_job_order_keeps_its_draft_revision_with_its_lines_and_prints() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();

    let draft = ok(send(
        &openworks,
        "/job-orders/save",
        "owner",
        "j1\nSet out the yard\n\nFence the gate",
    ));
    let again = ok(send(
        &openworks,
        "/job-orders/save",
        "manager",
        "j1\nSet out the yard\nClear the gate",
    ));

    assert_eq!(again, draft);
    assert_eq!(
        ok(send(&openworks, "/job-orders/get", "viewer", &draft)),
        format!(
            r#"[{{"id":"{draft}","job_id":"j1","revision":1,"status":"draft","issued_by":null,"issued_at":null,"received_by":null,"received_at":null,"lines":"Set out the yard\u000aClear the gate","ext":{{}}}}]"#
        )
    );
    assert_eq!(
        ok(send(&openworks, "/job-orders/print", "viewer", &draft)),
        "Job order J-2026-1, revision 1\ndraft\n1. Set out the yard\n2. Clear the gate\n"
    );
    assert_eq!(
        answer(&openworks, "/job-orders/save", "owner", "j1\n \n"),
        (400, "invalid: a job order needs a line".to_owned())
    );
    assert_eq!(answer(&openworks, "/job-orders/save", "viewer", "j1\nGo").0, 403);
    assert_eq!(answer(&openworks, "/job-orders/save", "member", "j1\nGo").0, 403);
    assert_eq!(answer(&openworks, "/job-orders/save", "member:plan", "j2\nGo").0, 404);
    assert_eq!(host.store().audits, 2);
    assert_eq!(host.store().events, [text("job_orders.save"), text("job_orders.save")]);
}

#[test]
fn an_issue_missing_a_job_field_or_a_line_is_refused_with_its_name() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    for (order, job, lines, missing) in [
        ("r-number", "no-number", &["Go"][..], "number"),
        ("r-client", "no-client", &["Go"], "client, site"),
        ("r-site", "no-site", &["Go"], "site"),
        ("r-dates", "no-dates", &["Go"], "dates"),
        ("r-lines", "j1", &[], "lines"),
    ] {
        host.store().draft(order, job, lines);
        assert_eq!(
            answer(&openworks, "/job-orders/issue", "owner", order),
            (400, format!("invalid: {order} needs {missing}"))
        );
    }
}

#[test]
fn issue_is_the_plan_sign_off_with_no_approval_and_received_marks_only_that_revision() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let first = ok(send(&openworks, "/job-orders/save", "owner", "j1\nSet out the yard"));
    let receive = |who: &str, id: &str| answer(&openworks, "/job-orders/receive", who, id);
    let not_issued = (400, format!("invalid: {first} is not the issued revision"));

    assert_eq!(
        answer(&openworks, "/job-orders/issue", "member", &first),
        (403, "needs plan".to_owned())
    );
    assert_eq!(receive("member", &first), not_issued);
    host.set_clock(5);
    assert_eq!(ok(send(&openworks, "/job-orders/issue", "member:plan", &first)), first);
    assert_eq!(host.store().asked, Vec::<Row>::new());
    assert_eq!(
        answer(&openworks, "/job-orders/issue", "owner", &first),
        (400, format!("invalid: {first} is issued and does not change"))
    );
    assert_eq!(receive("viewer", &first).0, 403);
    host.set_clock(9);
    assert_eq!(receive("member", &first), (200, first.clone()));
    host.set_clock(12);
    assert_eq!(receive("owner", &first), (200, first.clone()));
    let second = ok(send(&openworks, "/job-orders/save", "owner", "j1\nClear the gate"));
    ok(send(&openworks, "/job-orders/issue", "owner", &second));

    assert_eq!(
        ok(send(&openworks, "/job-orders/get", "viewer", &first)),
        format!(
            r#"[{{"id":"{first}","job_id":"j1","revision":1,"status":"superseded","issued_by":"member:plan","issued_at":{},"received_by":"member","received_at":{},"lines":"Set out the yard","ext":{{}}}}]"#,
            T0 + 5,
            T0 + 9
        )
    );
    assert_eq!(
        ok(send(&openworks, "/job-orders/print", "viewer", &first)),
        "Job order J-2026-1, revision 1\nsuperseded, issued by member:plan, received by member\n1. Set out the yard\n"
    );
    assert_eq!(
        ok(send(&openworks, "/job-orders/print", "viewer", &second)),
        "Job order J-2026-1, revision 2\nissued, issued by owner, not yet received\n1. Clear the gate\n"
    );
    assert_eq!(receive("member", &first), not_issued);
    assert_eq!(
        ok(send(&openworks, "/approvals/save-kind", "owner", "job_order plan")),
        "job_order"
    );
}

fn pdf(response: Response) -> Vec<u8> {
    let body = ok(response);
    let encoded = body.strip_prefix("data:application/pdf;base64,").unwrap();
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let sextets: Vec<u32> = encoded
        .bytes()
        .filter(|&byte| byte != b'=')
        .map(|byte| u32::try_from(digits.iter().position(|&digit| digit == byte).unwrap()).unwrap())
        .collect();
    let mut bytes = Vec::new();
    for chunk in sextets.chunks(4) {
        let joined = chunk.iter().fold(0, |joined, sextet| joined << 6 | sextet) << (6 * (4 - chunk.len()));
        bytes.extend(&joined.to_be_bytes()[1..chunk.len()]);
    }
    bytes
}

fn holds(pdf: &[u8], text: &str) -> bool {
    pdf.windows(text.len()).any(|window| window == text.as_bytes())
}

#[test]
fn an_issued_revision_prints_as_a_stable_pdf_under_the_current_letterhead() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let post = |path: &str, who: &str, body: &str| send(&openworks, path, who, body);
    let first = ok(post(
        "/job-orders/save",
        "owner",
        "j1\nSet out the yard\nFence the gate",
    ));

    assert_eq!(
        answer(&openworks, "/job-orders/pdf", "viewer", &first),
        (400, format!("invalid: {first} is a draft, not an issued revision"))
    );
    host.set_clock(5 * 60_000);
    ok(post("/job-orders/issue", "member:plan", &first));
    let issued = pdf(post("/job-orders/pdf", "viewer", &first));

    assert!(issued.starts_with(b"%PDF-"));
    assert_eq!(issued, include_bytes!("goldens/job_order_issued.pdf"));
    assert_eq!(issued, pdf(post("/job-orders/pdf", "member", &first)));
    assert!(holds(&issued, "Job order J-2026-1 revision 1"));
    assert!(holds(&issued, "First org"));
    assert_eq!(post("/job-orders/pdf", "other", &first).status, 403);

    host.set_clock(9 * 60_000);
    ok(post("/job-orders/receive", "member", &first));
    let received = pdf(post("/job-orders/pdf", "viewer", &first));

    assert_eq!(received, include_bytes!("goldens/job_order_received.pdf"));
    assert_ne!(received, issued);

    let second = ok(post("/job-orders/save", "owner", "j1\nClear the gate"));
    ok(post("/job-orders/issue", "owner", &second));
    let letterhead = "\nSiam Works Co., Ltd.\n99 Rama IV Road";
    assert_eq!(post("/orgs/letterhead", "manager", letterhead).status, 403);
    ok(post("/orgs/letterhead", "owner", letterhead));
    let headed = pdf(post("/job-orders/pdf", "viewer", &first));

    assert!(holds(&headed, "Siam Works Co., Ltd."));
    assert!(!holds(&headed, "First org"));
    assert_ne!(headed, received);
    assert_eq!(headed, pdf(post("/job-orders/pdf", "viewer", &first)));
}
