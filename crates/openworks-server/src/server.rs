use std::io::Write as _;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use openworks::{Caller, Host, Offer, Openworks, Refused, Request, Served, Via};
use openworks_core::{Fail, Id, Role, Tx, Value};
use serde_json::{Value as Json, json};

use crate::demo::Limit;
use crate::http::{self, Answer, Asked};
use crate::issuer::{Issuer, Signed};
use crate::routes::{Gate, Own};
use crate::store::Store;
use crate::{seed, session, tokens, web};

const READ_TIMEOUT: Duration = Duration::from_secs(10);

const DEMO_REQUESTS: u32 = 120;

const DEMO_WINDOW_MS: i64 = 60_000;

const MEMBER: &str = "select role from works.members where org_id = $1 and retired_at is null and (person_id = $2 or (person_id is null and email = $3))";

const ORG: &str = "insert into works.orgs (org_id, name, created_at) values ($1, $2, $3)";

const SANDBOXES: &str = "select count(org_id) from works.orgs";

const SANDBOX_LOCK: &str = "select 1 from pg_advisory_xact_lock(hashtext('openworks.sandbox'))";

const PROPOSE: &str = "insert into server.proposals (proposal_id, org_id, person_id, path, body, state, at) values ($1, $2, $3, $4, $5, 'open', $6)";

const OPEN: &str = "select proposal_id, path, body, at from server.proposals where org_id = $1 and person_id = $2 and state = 'open' order by at, proposal_id";

const CLOSE: &str = "update server.proposals set state = $4 where proposal_id = $1 and org_id = $2 and person_id = $3 and state = 'open' returning path, body";

const REOPEN: &str = "update server.proposals set state = 'open' where proposal_id = $1 and org_id = $2";

/// How the server runs: signing people in through an OIDC issuer, or as the public demo of at most `sandboxes` orgs.
pub enum Mode {
    Issuer(Issuer),
    Demo { sandboxes: i64 },
}

/// The standalone server: the router over the store, how people sign in and the web bundle.
pub struct Server<'a> {
    store: &'a Store,
    openworks: Openworks<&'a Store>,
    mode: Mode,
    web: PathBuf,
    limit: Limit,
}

impl<'a> Server<'a> {
    /// Routes the core's operations over the store; as the public demo it stores no files.
    pub fn new(store: &'a Store, mode: Mode, web: PathBuf) -> Result<Self, Refused> {
        if matches!(mode, Mode::Demo { .. }) {
            store.refuse_files();
        }
        Ok(Self {
            store,
            openworks: Openworks::new(store).build()?,
            mode,
            web,
            limit: Limit::new(DEMO_REQUESTS, DEMO_WINDOW_MS),
        })
    }

    /// Answers requests on `listener` one at a time, running due work every `every`.
    pub fn serve(&self, listener: TcpListener, every: Duration) {
        http::serve(
            listener,
            every,
            &http::Wall::start(),
            |stream| self.reply(stream),
            || {
                if let Err(fail) = self.openworks.run_due(self.store.now()) {
                    log(&format!("due work: {fail}"));
                }
            },
        );
    }

    /// Answers one request.
    pub fn answer(&self, asked: &Asked) -> Answer {
        let body = String::from_utf8_lossy(&asked.body);
        let demo = matches!(self.mode, Mode::Demo { .. });
        let own = Own::find(&asked.method, &asked.path).filter(|own| demo || *own != Own::Demo);
        let Some(own) = own else {
            return match (asked.method.as_str(), asked.path.as_str()) {
                ("POST", path) => self.route(asked, path, &body),
                ("GET" | "HEAD", path) if demo => web::banner(self.read(path)),
                ("GET" | "HEAD", path) => self.read(path),
                _ => Answer::text(405, "not a method this server answers"),
            };
        };
        let caller = match own.gate() {
            Gate::Anyone => None,
            Gate::Signed | Gate::Person => self.store.who(session::credential(asked)),
        };
        if let Some(refused) = own.gate().refuses(caller.as_ref()) {
            return refused;
        }
        match (own, caller.as_ref()) {
            (Own::Config, _) => Answer::json(200, self.config().to_string()),
            (Own::SignIn | Own::Demo, _) => self.sign_in(own, &body),
            (Own::OpenApi, _) => Answer::json(200, self.openworks.openapi()),
            (Own::Tokens, Some(caller)) => self.mint(caller),
            (Own::SignOut, Some(caller)) => self.sign_out(caller, session::credential(asked)),
            (Own::Inbox, Some(caller)) => self.inbox(caller),
            (Own::Close, Some(caller)) => self.close(asked, caller),
            (Own::Tokens | Own::SignOut | Own::Inbox | Own::Close, None) => Answer::text(401, "sign in"),
        }
    }

    /// Adds the first org and its owner; once there is an org it does nothing and answers that org's id.
    pub fn init(&self, name: &str, owner: &str) -> Result<Id, Fail> {
        let by = Id("init".to_owned());
        let mut org = None;
        self.store.transact(&mut |tx| {
            if let Some(Value::Text(found)) = tx.run(openworks_db::orgs::ALL, &[])?.into_iter().flatten().next() {
                org = Some((Id(found), false));
                return Ok(());
            }
            org = Some((self.add_org(tx, &by, name, "server.init")?, true));
            Ok(())
        })?;
        let (org, added) = org.ok_or_else(|| Fail::Store("init wrote nothing".to_owned()))?;
        if added {
            self.openworks.set_member(by, org.clone(), owner, Role::Owner)?;
        }
        Ok(org)
    }

    /// Adds a sandbox org of the demo's sample company with the visitor at `email` its owner, signed in; answers the org and their token, or `None` once the demo holds its most orgs.
    pub fn sandbox(&self, email: &str) -> Result<Option<(Id, String)>, Fail> {
        let Mode::Demo { sandboxes } = self.mode else {
            return Err(Fail::Invalid("only the public demo adds sandbox orgs".to_owned()));
        };
        let email = openworks::address(email)?;
        let person = Id(format!("demo:{email}"));
        let mut org = None;
        self.write(|tx| {
            tx.run(SANDBOX_LOCK, &[])?;
            let held = tx.run(SANDBOXES, &[])?;
            if matches!(held.first().map(Vec::as_slice), Some([Value::Int(held)]) if *held < sandboxes) {
                org = Some(self.add_org(tx, &person, seed::COMPANY, "server.sandbox")?);
            }
            Ok(())
        })?;
        let Some(org) = org else {
            return Ok(None);
        };
        self.openworks
            .set_member(person.clone(), org.clone(), &email, Role::Owner)?;
        let caller = Caller {
            person,
            email,
            org: org.clone(),
            via: Via::Person,
        };
        let mut token = String::new();
        self.write(|tx| {
            token = tokens::issue(tx, &caller, self.store.now())?;
            self.trail(tx, &caller.org, &caller.person, "server.sign-in", &caller.email)
        })?;
        seed::company(self.store.now(), &|path, body| {
            let response = self.openworks.handle(&Request {
                path: path.to_owned(),
                credential: token.clone(),
                idempotency_key: Some(format!("seed {path} {body}")),
                body: body.to_owned(),
            });
            match response.status {
                200 => Ok(response.body),
                status => Err(Fail::Store(format!(
                    "seeding {path} answered {status}: {}",
                    response.body
                ))),
            }
        })?;
        Ok(Some((org, token)))
    }

    fn add_org(&self, tx: &mut dyn Tx, by: &Id, name: &str, operation: &str) -> Result<Id, Fail> {
        let id = self.store.id();
        tx.run(ORG, &[text(&id.0), text(name.trim()), Value::Int(self.store.now())])?;
        self.trail(tx, &id, by, operation, name.trim())?;
        Ok(id)
    }

    fn try_it(&self, email: &str) -> Answer {
        match self.sandbox(email) {
            Ok(Some((org, token))) => {
                Answer::json(200, json!({"token": token, "org": org.0}).to_string()).with(session::keep(&token))
            }
            Ok(None) => web::full(),
            Err(fail) => failed(&fail),
        }
    }

    fn read(&self, path: &str) -> Answer {
        match self.openworks.app(path) {
            Some(Served::File { kind, body }) => Answer::file(kind, body),
            Some(Served::Page { head }) => web::page(&self.web, &head),
            Some(Served::Moved(to)) => Answer::moved(&to),
            None => web::file(&self.web, path),
        }
    }

    fn reply(&self, stream: &TcpStream) {
        if stream.set_read_timeout(Some(READ_TIMEOUT)).is_err() {
            return;
        }
        let answer = match http::read(stream) {
            Ok(asked) if self.limited(&asked, stream) => Answer::text(429, "too many requests, try again in a minute"),
            Ok(asked) => self.answer(&asked),
            Err(refused) => refused,
        };
        if let Err(error) = http::write(stream, &answer) {
            log(&format!("reply: {error}"));
        }
    }

    fn limited(&self, asked: &Asked, stream: &TcpStream) -> bool {
        let client = asked
            .header("fly-client-ip")
            .map(str::to_owned)
            .or_else(|| stream.peer_addr().ok().map(|peer| peer.ip().to_string()));
        matches!(self.mode, Mode::Demo { .. }) && !self.limit.allows(&client.unwrap_or_default(), self.store.now())
    }

    fn config(&self) -> Json {
        match &self.mode {
            Mode::Issuer(issuer) => json!({"issuer": issuer.url(), "client_id": issuer.client()}),
            Mode::Demo { .. } => json!({"demo": true}),
        }
    }

    fn sign_in(&self, own: Own, body: &str) -> Answer {
        let Ok(asked) = serde_json::from_str::<Json>(body) else {
            return Answer::text(
                400,
                "the body is a JSON object of org and id_token, or email on the demo",
            );
        };
        let field = |name: &str| asked.get(name).and_then(Json::as_str).unwrap_or_default();
        if own == Own::Demo && field("org").is_empty() {
            return self.try_it(field("email"));
        }
        let signed = match (&self.mode, own) {
            (Mode::Issuer(issuer), Own::SignIn) => issuer.check(field("id_token"), self.store.now() / 1000),
            (Mode::Demo { .. }, Own::Demo) => Ok(Signed {
                subject: format!("demo:{}", field("email").trim().to_lowercase()),
                email: field("email").to_owned(),
            }),
            _ => Err("this server signs in another way; see /auth/config".to_owned()),
        };
        let signed = match signed {
            Ok(signed) => signed,
            Err(why) => return Answer::text(401, &why),
        };
        let caller = Caller {
            person: Id(signed.subject),
            email: signed.email.trim().to_lowercase(),
            org: Id(field("org").to_owned()),
            via: Via::Person,
        };
        let mut token = String::new();
        self.write(|tx| {
            let member = tx.run(
                MEMBER,
                &[text(&caller.org.0), text(&caller.person.0), text(&caller.email)],
            )?;
            if member.is_empty() {
                return Err(Fail::NotMember);
            }
            token = tokens::issue(tx, &caller, self.store.now())?;
            self.trail(tx, &caller.org, &caller.person, "server.sign-in", &caller.email)
        })
        .map_or_else(
            |fail| failed(&fail),
            |()| Answer::json(200, json!({"token": token}).to_string()).with(session::keep(&token)),
        )
    }

    fn mint(&self, caller: &Caller) -> Answer {
        let assistant = Caller {
            via: Via::Assistant,
            ..caller.clone()
        };
        let mut token = String::new();
        self.write(|tx| {
            token = tokens::issue(tx, &assistant, self.store.now())?;
            self.trail(tx, &caller.org, &caller.person, "server.token", "assistant")
        })
        .map_or_else(
            |fail| failed(&fail),
            |()| Answer::json(200, json!({"token": token}).to_string()),
        )
    }

    fn sign_out(&self, caller: &Caller, token: &str) -> Answer {
        self.write(|tx| {
            tokens::revoke(tx, caller, token)?;
            self.trail(tx, &caller.org, &caller.person, "server.sign-out", "")
        })
        .map_or_else(
            |fail| failed(&fail),
            |()| Answer::text(200, "signed out").with(session::end()),
        )
    }

    fn route(&self, asked: &Asked, path: &str, body: &str) -> Answer {
        if let Some(caller) = self
            .store
            .who(session::credential(asked))
            .filter(|caller| caller.via == Via::Assistant)
        {
            let offer = self
                .openworks
                .tools()
                .into_iter()
                .find(|tool| tool.path == path)
                .map(|tool| tool.offer);
            match offer {
                Some(Offer::Read) => {}
                Some(Offer::Proposal) => return self.propose(&caller, path, body),
                Some(Offer::ByHand) | None => return Answer::text(403, "not offered to an assistant"),
            }
        }
        let response = self.openworks.handle(&Request {
            path: path.to_owned(),
            credential: session::credential(asked).to_owned(),
            idempotency_key: asked.header("idempotency-key").map(str::to_owned),
            body: body.to_owned(),
        });
        answered(response.status, response.body)
    }

    fn propose(&self, caller: &Caller, path: &str, body: &str) -> Answer {
        let id = self.store.id();
        self.write(|tx| {
            let at = self.store.now();
            tx.run(
                PROPOSE,
                &[
                    text(&id.0),
                    text(&caller.org.0),
                    text(&caller.person.0),
                    text(path),
                    text(body),
                    Value::Int(at),
                ],
            )?;
            self.trail(tx, &caller.org, &caller.person, "inbox.propose", path)
        })
        .map_or_else(
            |fail| failed(&fail),
            |()| Answer::json(202, json!({"proposal": id.0}).to_string()),
        )
    }

    fn inbox(&self, caller: &Caller) -> Answer {
        let mut rows = Vec::new();
        let read = self.store.transact(&mut |tx| {
            rows = tx.run(OPEN, &[text(&caller.org.0), text(&caller.person.0)])?;
            Ok(())
        });
        if let Err(fail) = read {
            return failed(&fail);
        }
        let proposals: Vec<Json> = rows
            .into_iter()
            .filter_map(|row| match <[Value; 4]>::try_from(row) {
                Ok([Value::Text(id), Value::Text(path), Value::Text(body), Value::Int(at)]) => {
                    Some(json!({"id": id, "path": path, "body": body, "at": at}))
                }
                _ => None,
            })
            .collect();
        Answer::json(200, Json::Array(proposals).to_string())
    }

    fn close(&self, asked: &Asked, caller: &Caller) -> Answer {
        let rest = asked.path.trim_start_matches("/inbox/");
        let (id, state) = match rest.rsplit_once('/') {
            Some((id, "confirm")) => (id, "done"),
            Some((id, "decline")) => (id, "declined"),
            _ => return Answer::text(404, "no such operation"),
        };
        let mut proposal = None;
        let closed = self.write(|tx| {
            let rows = tx.run(
                CLOSE,
                &[text(id), text(&caller.org.0), text(&caller.person.0), text(state)],
            )?;
            proposal = match rows.into_iter().next().as_deref() {
                Some([Value::Text(path), Value::Text(body)]) => Some((path.clone(), body.clone())),
                _ => return Err(Fail::NotFound),
            };
            if state == "declined" {
                self.trail(tx, &caller.org, &caller.person, "inbox.decline", id)?;
            }
            Ok(())
        });
        if let Err(fail) = closed {
            return failed(&fail);
        }
        let Some((path, body)) = proposal else {
            return Answer::text(404, "no such proposal");
        };
        if state == "declined" {
            return Answer::text(200, "declined");
        }
        let response = self.openworks.handle(&Request {
            path,
            credential: session::credential(asked).to_owned(),
            idempotency_key: Some(id.to_owned()),
            body,
        });
        if response.status != 200 {
            let reopened = self.write(|tx| {
                tx.run(REOPEN, &[text(id), text(&caller.org.0)])?;
                self.trail(tx, &caller.org, &caller.person, "inbox.reopen", id)
            });
            if let Err(fail) = reopened {
                log(&format!("reopen {id}: {fail}"));
            }
        }
        answered(response.status, response.body)
    }

    fn write(&self, mut work: impl FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<(), Fail> {
        self.store.transact(&mut work)
    }

    fn trail(&self, tx: &mut dyn Tx, org: &Id, person: &Id, operation: &str, body: &str) -> Result<(), Fail> {
        let at = Value::Int(self.store.now());
        tx.run(
            openworks_db::AUDIT,
            &[
                text(&self.store.id().0),
                text(&org.0),
                text(&person.0),
                text(operation),
                at.clone(),
            ],
        )?;
        tx.run(
            openworks_db::EVENT,
            &[text(&self.store.id().0), text(&org.0), text(operation), text(body), at],
        )?;
        Ok(())
    }
}

fn answered(status: u16, body: String) -> Answer {
    if status == 200 && (body.starts_with('{') || body.starts_with('[')) {
        Answer::json(status, body)
    } else {
        Answer::text(status, &body)
    }
}

fn failed(fail: &Fail) -> Answer {
    let status = match fail {
        Fail::NotFound => 404,
        Fail::NotMember | Fail::Needs(_) => 403,
        Fail::Invalid(_) => 400,
        Fail::Stale(_) => 409,
        Fail::Undeclared(_) | Fail::Store(_) => 500,
    };
    Answer::text(status, &fail.to_string())
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

pub(crate) fn log(line: &str) {
    writeln!(std::io::stderr(), "{line}").ok();
}
