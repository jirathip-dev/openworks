#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod common;

use std::cell::RefCell;

use openworks::{Caller, Files, Host, Openworks, Request, Via};
use openworks_core::{
    Approval, Declaration, Fail, Id, Mount, Pack, Reach, Right, Rights, Role, Row, Scope, Tx, Value, Who, Word,
};
use openworks_db::{AUDIT, EVENT, TABLES, approvals, members, projects, rights, teams, workers};

const T0: i64 = 1_700_000_000_000;

const HANDOVER: Right = Right::Pack("example.handover");

const HAND_OVER: Declaration =
    openworks_core::closed!("hand-over", right: HANDOVER, |who, body| Ok(format!("{} {body}", who.person.0)));

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn plain(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        _ => String::new(),
    }
}

#[derive(Clone, Default)]
struct Store {
    members: Vec<(String, Role)>,
    teams: Vec<String>,
    workers: Vec<[Value; 3]>,
    team_rights: Vec<(String, String)>,
    member_rights: Vec<(String, String)>,
    projects: Vec<(String, Vec<(String, String)>)>,
    approvals: Vec<(Value, Value, Value)>,
    decided: Vec<Value>,
    audits: Vec<(String, String, i64)>,
    events: Vec<(String, String)>,
}

impl Store {
    fn email(person: &Value) -> String {
        format!("{}@o.test", plain(person))
    }

    fn given(&self, person: &Value) -> Vec<Row> {
        let teams: Vec<String> = self
            .workers
            .iter()
            .filter(|worker| worker[2] == *person)
            .map(|worker| plain(&worker[1]))
            .collect();
        let mut keys: Vec<String> = self
            .team_rights
            .iter()
            .filter(|(team, _)| teams.contains(team))
            .chain(
                self.member_rights
                    .iter()
                    .filter(|(email, _)| *email == Self::email(person)),
            )
            .map(|(_, key)| key.clone())
            .collect();
        keys.sort();
        keys.dedup();
        keys.iter().map(|key| vec![text(key)]).collect()
    }

    fn held(&self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        Some(match sql {
            rights::MEMBER => self
                .members
                .iter()
                .filter(|(email, _)| p[1] == text(email))
                .map(|(email, _)| vec![text(email)])
                .collect(),
            rights::TEAM => self
                .team_rights
                .iter()
                .filter(|(team, _)| p[1] == text(team))
                .map(|(_, key)| vec![text(key)])
                .collect(),
            rights::HELD => {
                let teams = self.team_rights.iter().map(|(team, key)| ("team", team, key));
                let people = self.member_rights.iter().map(|(email, key)| ("person", email, key));
                teams
                    .chain(people)
                    .map(|(kind, holder, key)| vec![text(kind), text(holder), text(key)])
                    .collect()
            }
            _ => return None,
        })
    }

    fn grants(&mut self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        let table = match sql {
            rights::GIVE_TEAM | rights::TAKE_TEAM => &mut self.team_rights,
            rights::GIVE_MEMBER | rights::TAKE_MEMBER => &mut self.member_rights,
            _ => return None,
        };
        let grant = (plain(&p[1]), plain(&p[2]));
        table.retain(|held| *held != grant);
        if matches!(sql, rights::GIVE_TEAM | rights::GIVE_MEMBER) {
            table.push(grant);
        }
        Some(Vec::new())
    }

    fn worker_rows(&mut self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        let row = |worker: &[Value; 3]| {
            vec![
                worker[0].clone(),
                text("name"),
                text(""),
                worker[1].clone(),
                Value::Null,
                worker[2].clone(),
                Value::Int(1),
            ]
        };
        Some(match sql {
            workers::GET | workers::ME => {
                let at = if sql == workers::GET { 0 } else { 2 };
                self.workers
                    .iter()
                    .filter(|worker| worker[at] == p[1])
                    .map(row)
                    .collect()
            }
            workers::ADD => {
                self.workers.push([p[1].clone(), p[4].clone(), p[6].clone()]);
                Vec::new()
            }
            workers::SAVE => {
                let saved = self.workers.iter_mut().find(|worker| worker[0] == p[1])?;
                *saved = [p[1].clone(), p[4].clone(), p[6].clone()];
                vec![vec![p[1].clone()]]
            }
            _ => return None,
        })
    }

    fn project_rows(&mut self, sql: &str, p: &[Value]) -> Option<Vec<Row>> {
        Some(match sql {
            projects::GET | projects::ARCHIVE => self
                .projects
                .iter()
                .filter(|(id, staff)| {
                    p[1] == text(id)
                        && (sql == projects::ARCHIVE
                            || p[2] == Value::Null
                            || staff.iter().any(|(person, _)| p[2] == text(person)))
                })
                .map(|(id, _)| vec![text(id)])
                .collect(),
            _ => return None,
        })
    }
}

impl Tx for Store {
    fn run(&mut self, sql: &'static str, p: &[Value]) -> Result<Vec<Row>, Fail> {
        if let Some(rows) = self
            .grants(sql, p)
            .or_else(|| self.held(sql, p))
            .or_else(|| self.worker_rows(sql, p))
            .or_else(|| self.project_rows(sql, p))
        {
            return Ok(rows);
        }
        Ok(match sql {
            members::FIND => self
                .members
                .iter()
                .filter(|(email, _)| *email == Self::email(&p[1]))
                .map(|(_, role)| vec![text(role.name())])
                .collect(),
            rights::GIVEN => self.given(&p[1]),
            teams::GET => self
                .teams
                .iter()
                .filter(|team| p[1] == text(team))
                .map(|team| vec![text(team), text(team)])
                .collect(),
            AUDIT => {
                let Value::Int(at) = p[4] else {
                    panic!("an audit row has a time")
                };
                self.audits.push((plain(&p[2]), plain(&p[3]), at));
                Vec::new()
            }
            EVENT => {
                self.events.push((plain(&p[2]), plain(&p[3])));
                Vec::new()
            }
            approvals::OPEN => self
                .approvals
                .iter()
                .filter(|(id, _, _)| *id == p[1] && !self.decided.contains(id))
                .map(|(_, project, asker)| {
                    vec![text("example.handover"), project.clone(), asker.clone(), text("thing")]
                })
                .collect(),
            approvals::DECIDE => {
                self.decided.push(p[1].clone());
                Vec::new()
            }
            _ => Vec::new(),
        })
    }
}

#[derive(Default)]
struct Office {
    store: RefCell<Store>,
    takes: Option<Right>,
    asked: RefCell<Vec<(String, Right)>>,
}

impl Host for &Office {
    fn who(&self, credential: &str) -> Option<Caller> {
        Some(Caller {
            person: Id(credential.to_owned()),
            email: format!("{credential}@o.test"),
            org: Id("o1".to_owned()),
            via: Via::Person,
        })
    }

    fn transact(&self, work: &mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<(), Fail> {
        let mut pending = self.store.borrow().clone();
        work(&mut pending)?;
        *self.store.borrow_mut() = pending;
        Ok(())
    }

    fn id(&self) -> Id {
        Id("id".to_owned())
    }

    fn now(&self) -> i64 {
        T0
    }

    fn files(&self) -> &dyn Files {
        &common::NoFiles
    }

    fn name(&self, _: &str) -> Option<String> {
        None
    }

    fn keeps(&self, caller: &Caller, right: Right) -> bool {
        self.asked.borrow_mut().push((caller.person.0.clone(), right));
        Some(right) != self.takes
    }
}

fn office(takes: Option<Right>) -> Office {
    let person = |name: &str, role| (format!("{name}@o.test"), role);
    let staff = |person: &str, role: &str| (person.to_owned(), role.to_owned());
    let store = Store {
        members: vec![
            person("owner", Role::Owner),
            person("manager", Role::Manager),
            person("ada", Role::Member),
            person("bo", Role::Member),
            person("viewer", Role::Viewer),
        ],
        teams: vec!["planning".to_owned(), "yard".to_owned()],
        workers: vec![
            [text("w-ada"), Value::Null, text("ada")],
            [text("w-bo"), Value::Null, text("bo")],
            [text("w-viewer"), Value::Null, text("viewer")],
            [text("w-hand"), Value::Null, Value::Null],
        ],
        projects: vec![
            ("p1".to_owned(), vec![staff("ada", "lead"), staff("bo", "hand")]),
            ("p2".to_owned(), Vec::new()),
        ],
        approvals: vec![
            (text("a1"), text("p1"), text("bo")),
            (text("a2"), text("p2"), text("bo")),
            (text("a3"), Value::Null, text("bo")),
        ],
        ..Store::default()
    };
    Office {
        store: RefCell::new(store),
        takes,
        asked: RefCell::new(Vec::new()),
    }
}

fn openworks(office: &Office) -> Openworks<&Office> {
    let pack = Pack {
        rights: vec![HANDOVER],
        mounts: vec![Mount::new("/example", "example").operation(&HAND_OVER, Reach::Org)],
        approvals: vec![Approval {
            key: "example.handover",
            needs: HANDOVER,
            signature: false,
        }],
        ..Pack::default()
    };
    Openworks::new(office).pack(pack).build().unwrap()
}

fn post(openworks: &Openworks<&Office>, path: &str, who: &str, body: &str) -> (u16, String) {
    let response = openworks.handle(&Request {
        path: path.to_owned(),
        credential: who.to_owned(),
        idempotency_key: Some(format!("{path} {body}")),
        body: body.to_owned(),
    });
    (response.status, response.body)
}

fn ok(answer: (u16, String)) -> String {
    assert_eq!(answer.0, 200, "{}", answer.1);
    answer.1
}

fn mine(openworks: &Openworks<&Office>, who: &str) -> String {
    ok(post(openworks, "/rights/mine", who, ""))
}

fn give(openworks: &Openworks<&Office>, grant: &str) {
    ok(post(openworks, "/rights/give", "owner", grant));
}

fn worker(id: &str, team: &str, person: &str) -> String {
    format!("{id}\nname\n\n{team}\n\n{person}")
}

fn needs(what: &str) -> (u16, String) {
    (403, format!("needs {what}"))
}

fn place(openworks: &Openworks<&Office>, id: &str, team: &str, person: &str) {
    ok(post(openworks, "/workers/save", "owner", &worker(id, team, person)));
}

#[test]
fn a_company_role_holds_its_words_and_rights() {
    use Scope::{All, Own};
    let words = [
        (Role::Owner, [Some(All), Some(All), Some(All), Some(All)]),
        (Role::Manager, [Some(All), Some(All), None, None]),
        (Role::Member, [Some(Own), Some(Own), None, None]),
        (Role::Viewer, [Some(All), None, None, None]),
    ];
    assert_eq!(Word::ALL, [Word::Read, Word::Write, Word::Members, Word::Settings]);
    assert_eq!(words.map(|(role, _)| role), Role::ALL);
    for (role, scopes) in words {
        for (word, scope) in Word::ALL.into_iter().zip(scopes) {
            assert_eq!(role.grants(word), scope, "{} {}", role.name(), word.name());
        }
    }
    let office = office(None);
    let openworks = openworks(&office);
    for (who, held) in [
        (
            "owner",
            "owner\nplan\napprove\nequipment\ndocuments\nmanpower\nexample.handover",
        ),
        ("manager", "manager\nplan\napprove\nequipment\ndocuments\nmanpower"),
        ("ada", "member"),
        ("viewer", "viewer"),
    ] {
        assert_eq!(mine(&openworks, who), held);
    }
    assert_eq!(
        ok(post(&openworks, "/rights/list", "viewer", "")),
        "plan\napprove\nequipment\ndocuments\nmanpower\nexample.handover"
    );
}

#[test]
fn every_declared_operation_answers_as_the_role_table_says() {
    for mount in openworks::mounts() {
        for &(declaration, _) in mount.operations() {
            let path = mount.path(declaration);
            let needs = format!("needs {}", declaration.needs().name());
            for role in Role::ALL {
                let host: common::TestHost = common::TestHost::default();
                let openworks = common::staffed(&host, None);
                let who = Who {
                    person: Id(String::new()),
                    org: Id(String::new()),
                    role,
                    rights: Rights::resolve(role, &Right::CORE, &[], &|_| true),
                    via: Via::Person,
                };

                let answered = common::send(&openworks, &path, &format!("{}@o.test", role.name()), Some("k"), "");

                let at = format!("{path} as {}", role.name());
                if who.holds(declaration.needs()) == Some(Scope::All) {
                    assert_ne!(answered.body, needs, "{at}");
                } else if who.holds(declaration.needs()).is_none() {
                    assert_eq!((answered.status, answered.body), (403, needs.clone()), "{at}");
                    assert!(host.committed.borrow().statements.is_empty(), "{at}");
                }
            }
        }
    }
}

#[test]
fn a_member_holds_a_right_only_on_their_projects() {
    let office = office(None);
    let openworks = openworks(&office);

    assert_eq!(post(&openworks, "/projects/archive", "ada", "p1"), needs("plan"));
    give(&openworks, "person ada@o.test plan");

    assert_eq!(ok(post(&openworks, "/projects/archive", "ada", "p1")), "p1");
    assert_eq!(post(&openworks, "/projects/archive", "ada", "p2").0, 404);
    assert_eq!(ok(post(&openworks, "/projects/archive", "manager", "p2")), "p2");
}

#[test]
fn a_project_role_gives_no_right() {
    let office = office(None);
    let openworks = openworks(&office);
    let both = |path: &str| ["ada", "bo"].map(|who| post(&openworks, path, who, "p1"));

    assert_eq!(both("/projects/archive"), [needs("plan"), needs("plan")]);
    give(&openworks, "team planning plan");
    for person in ["w-ada", "w-bo"] {
        place(&openworks, person, "planning", &person["w-".len()..]);
    }
    assert_eq!(
        both("/projects/archive"),
        [(200, "p1".to_owned()), (200, "p1".to_owned())]
    );
    assert_eq!(
        both("/rights/mine"),
        [(200, "member\nplan".to_owned()), (200, "member\nplan".to_owned())]
    );
}

#[test]
fn a_team_gives_its_rights_to_the_people_in_it() {
    let office = office(None);
    let openworks = openworks(&office);
    place(&openworks, "w-ada", "yard", "ada");
    assert_eq!(mine(&openworks, "ada"), "member");

    give(&openworks, "team yard equipment");
    give(&openworks, "team yard plan");

    assert_eq!(mine(&openworks, "ada"), "member\nplan\nequipment");
    assert_eq!(mine(&openworks, "bo"), "member");
    ok(post(&openworks, "/rights/take", "owner", "team yard plan"));
    assert_eq!(mine(&openworks, "ada"), "member\nequipment");
}

#[test]
fn an_extra_gives_one_person_a_right() {
    let office = office(None);
    let openworks = openworks(&office);

    give(&openworks, "person ada@o.test approve");

    assert_eq!(mine(&openworks, "ada"), "member\napprove");
    assert_eq!(mine(&openworks, "bo"), "member");
    give(&openworks, "person manager@o.test example.handover");
    assert_eq!(
        mine(&openworks, "manager"),
        "manager\nplan\napprove\nequipment\ndocuments\nmanpower\nexample.handover"
    );
}

#[test]
fn a_viewer_holds_no_right_whatever_their_team() {
    let office = office(None);
    let openworks = openworks(&office);
    give(&openworks, "team planning plan");
    place(&openworks, "w-viewer", "planning", "viewer");

    give(&openworks, "person viewer@o.test approve");

    assert_eq!(mine(&openworks, "viewer"), "viewer");
    assert_eq!(post(&openworks, "/projects/archive", "viewer", "p1"), needs("plan"));
}

#[test]
fn a_pack_right_goes_by_team_and_by_person_and_gates_an_operation() {
    let office = office(None);
    let openworks = openworks(&office);
    let hand_over = |who: &str| post(&openworks, "/example/hand-over", who, "j1");
    let refused = needs("example.handover");
    assert_eq!(hand_over("ada"), refused);
    assert_eq!(hand_over("manager"), refused);

    give(&openworks, "person bo@o.test example.handover");
    give(&openworks, "team yard example.handover");
    place(&openworks, "w-ada", "yard", "ada");

    assert_eq!(ok(hand_over("ada")), "ada j1");
    assert_eq!(ok(hand_over("bo")), "bo j1");
    assert_eq!(ok(hand_over("owner")), "owner j1");
    assert_eq!(hand_over("manager"), refused);
    let undeclared = Pack {
        mounts: vec![Mount::new("/example", "example").operation(&HAND_OVER, Reach::Org)],
        ..Pack::default()
    };
    let refused = Openworks::new(&office).pack(undeclared).build().err();
    assert_eq!(refused, Some(openworks::Refused::UndeclaredRight("example.handover")));
    let twice = Pack {
        rights: vec![Right::Pack("plan")],
        ..Pack::default()
    };
    let refused = Openworks::new(&office).pack(twice).build().err();
    assert_eq!(refused, Some(openworks::Refused::DuplicateRight("plan")));
}

#[test]
fn only_an_owner_gives_or_takes_and_the_trail_says_who_and_when() {
    let office = office(None);
    let openworks = openworks(&office);

    for who in ["manager", "ada", "viewer"] {
        for path in ["/rights/give", "/rights/take", "/rights/held"] {
            let answer = post(&openworks, path, who, "team planning plan");
            assert_eq!(answer, (403, "needs members".to_owned()), "{path} as {who}");
        }
    }
    assert_eq!(office.store.borrow().team_rights, Vec::new());
    assert_eq!(office.store.borrow().audits, Vec::new());

    give(&openworks, "team planning plan");
    give(&openworks, "person ADA@o.test approve");
    let refusals = [
        ("team planning fly", 400),
        ("team nobody plan", 404),
        ("person stranger@o.test plan", 400),
        ("everyone plan", 400),
    ];
    for (body, status) in refusals {
        assert_eq!(post(&openworks, "/rights/give", "owner", body).0, status, "{body}");
    }
    assert_eq!(
        ok(post(&openworks, "/rights/held", "owner", "")),
        "team planning plan\nperson ada@o.test approve"
    );
    assert_eq!(
        ok(post(&openworks, "/rights/take", "owner", "person ada@o.test approve")),
        "person ada@o.test approve"
    );

    let store = office.store.borrow();
    assert_eq!(store.member_rights, Vec::new());
    let by_owner = |op: &str| ("owner".to_owned(), format!("rights.{op}"), T0);
    assert_eq!(store.audits, [by_owner("give"), by_owner("give"), by_owner("take")]);
    let bodies: Vec<&str> = store.events.iter().map(|(_, body)| body.as_str()).collect();
    assert_eq!(
        bodies,
        [
            "team planning plan",
            "person ADA@o.test approve",
            "person ada@o.test approve"
        ]
    );
}

#[test]
fn moving_a_user_into_a_team_with_rights_is_the_owners() {
    let office = office(None);
    let openworks = openworks(&office);
    give(&openworks, "team planning plan");
    let save = |who: &str, id: &str, team: &str, person: &str| {
        let answer = post(&openworks, "/workers/save", who, &worker(id, team, person));
        if answer.0 == 200 { "saved".to_owned() } else { answer.1 }
    };

    assert_eq!(save("manager", "w-ada", "planning", "ada"), "needs members");
    assert_eq!(save("manager", "w-hand", "planning", "zed"), "needs members");
    assert_eq!(save("manager", "w-hand", "planning", ""), "saved");
    assert_eq!(save("manager", "w-ada", "yard", "ada"), "saved");
    assert_eq!(mine(&openworks, "ada"), "member");

    assert_eq!(save("owner", "w-ada", "planning", "ada"), "saved");
    assert_eq!(mine(&openworks, "ada"), "member\nplan");
    assert_eq!(save("manager", "w-ada", "planning", "ada"), "saved");
    assert_eq!(save("manager", "w-ada", "yard", "ada"), "needs members");
    assert_eq!(save("manager", "w-ada", "planning", ""), "needs members");
}

#[test]
fn the_schema_holds_no_deny() {
    let columns = |name: &str| TABLES.iter().find(|table| table.name == name).unwrap().columns;

    assert_eq!(columns("team_rights"), ["team_id", "right_key"]);
    assert_eq!(columns("member_rights"), ["email", "right_key"]);
}

#[test]
fn a_host_takes_a_right_away_and_cannot_give_one() {
    let narrowing = office(Some(Right::Approve));
    let openworks = openworks(&narrowing);
    give(&openworks, "person ada@o.test plan");
    give(&openworks, "person ada@o.test approve");

    assert_eq!(mine(&openworks, "ada"), "member\nplan");
    assert_eq!(
        mine(&openworks, "manager"),
        "manager\nplan\nequipment\ndocuments\nmanpower"
    );

    let open = office(None);
    let openworks = self::openworks(&open);
    open.asked.borrow_mut().clear();
    assert_eq!(mine(&openworks, "bo"), "member");
    assert_eq!(post(&openworks, "/projects/archive", "bo", "p1"), needs("plan"));
    assert_eq!(
        mine(&openworks, "manager"),
        "manager\nplan\napprove\nequipment\ndocuments\nmanpower"
    );
    let held = Right::CORE.map(|right| ("manager".to_owned(), right));
    assert_eq!(*open.asked.borrow(), held);
}

#[test]
fn a_member_given_a_kind_s_right_decides_only_their_projects_approvals_of_it() {
    let office = office(None);
    let openworks = openworks(&office);
    let decide = |who: &str, id: &str| post(&openworks, "/approvals/decide", who, &format!("{id} yes"));
    give(&openworks, "person ada@o.test approve");
    assert_eq!(decide("ada", "a1"), needs("example.handover"));
    assert_eq!(decide("manager", "a1"), needs("example.handover"));

    give(&openworks, "person ada@o.test example.handover");

    assert_eq!(decide("ada", "a2").0, 404);
    assert_eq!(decide("ada", "a3").0, 404);
    assert_eq!(ok(decide("ada", "a1")), "a1 approved");
    assert_eq!(ok(decide("owner", "a2")), "a2 approved");
    assert_eq!(ok(decide("owner", "a3")), "a3 approved");
    assert_eq!(office.store.borrow().decided, [text("a1"), text("a2"), text("a3")]);
}
