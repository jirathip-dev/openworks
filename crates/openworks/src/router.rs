use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use openworks_core::{
    App, Approval, Call, Change, Declaration, Extension, Fail, Handler, Hook, Id, Kind, Mount, Needs, Pack, Print,
    Reach, Right, Rights, Role, Row, Tx, Value, Who,
};

pub use apps::Served;
pub(crate) use kept::{Basis, Kept};
pub use openworks_core::{Files, Offer, Via};
pub(crate) use series::UtcOffset;
pub use series::{Period, Series};

mod apps;
mod due;
mod idempotency;
pub(crate) mod json;
pub(crate) mod kept;
mod mcp;
mod rights;
mod series;

const AFTER_COMMIT_ATTEMPTS: usize = 3;

const TEXT_LIMIT: usize = 1024 * 1024;

/// The person a credential signs in, by the host's id and email, the org they act for and who acts for them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub person: Id,
    pub email: String,
    pub org: Id,
    pub via: Via,
}

/// What openworks needs from the program that embeds it.
pub trait Host {
    fn who(&self, credential: &str) -> Option<Caller>;
    fn transact(&self, work: &mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<(), Fail>;
    fn id(&self) -> Id;
    fn now(&self) -> i64;
    fn files(&self) -> &dyn Files;
    fn name(&self, key: &str) -> Option<String>;

    fn keeps(&self, _caller: &Caller, _right: Right) -> bool {
        true
    }
}

/// A call to an operation, as the host's transport hands it over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub path: String,
    pub credential: String,
    pub idempotency_key: Option<String>,
    pub body: String,
}

/// The answer to a request, with an HTTP status code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

/// Why `build` refused the mounts or the apps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    DuplicatePath(String),
    Unscoped(Vec<&'static str>),
    UndeclaredRight(&'static str),
    DuplicateRight(&'static str),
    AppPath { path: String, app: String },
    AppClash { path: String, app: String, with: String },
}

/// An operation an assistant may call: its tool name, its path, the word or right it needs and whether it reads or proposes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub path: String,
    pub needs: Needs,
    pub offer: Offer,
}

#[derive(Clone, Copy)]
struct Route {
    declaration: &'static Declaration,
    reach: Reach,
    key: &'static str,
}

/// Builds an `Openworks` from a host and its mounts.
pub struct Builder<H> {
    host: H,
    mounts: Vec<Mount>,
    hooks: Vec<Box<dyn Hook>>,
    extensions: Vec<&'static Extension>,
    approvals: Vec<Approval>,
    prints: Vec<Print>,
    rights: Vec<Right>,
    apps: Vec<App>,
}

impl<H: Host> Builder<H> {
    /// Adds a pack: its rights, mounts, hooks, extensions, approval kinds, prints and apps.
    #[must_use]
    pub fn pack(mut self, pack: Pack) -> Self {
        self.rights.extend(pack.rights);
        self.mounts.extend(pack.mounts);
        self.hooks.extend(pack.hooks);
        self.extensions.extend(pack.extensions);
        self.approvals.extend(pack.approvals);
        self.prints.extend(pack.prints);
        self.apps.extend(pack.apps);
        self
    }

    /// Adds a phone app.
    #[must_use]
    pub fn app(mut self, app: App) -> Self {
        self.apps.push(app);
        self
    }

    /// Adds a mount.
    #[must_use]
    pub fn mount(mut self, mount: Mount) -> Self {
        self.mounts.push(mount);
        self
    }

    /// Adds a hook, run after the ones already added.
    #[must_use]
    pub fn hook(mut self, hook: impl Hook + 'static) -> Self {
        self.hooks.push(Box::new(hook));
        self
    }

    /// Routes every mounted operation; refuses a duplicate path, a right declared twice or needed undeclared, an unscoped query or an app at a path in use.
    pub fn build(self) -> Result<Openworks<H>, Refused> {
        rights::declared(&self.rights, &self.mounts, &self.approvals)?;
        let mut routes = HashMap::new();
        for mount in &self.mounts {
            for &(declaration, reach) in mount.operations() {
                let path = mount.path(declaration);
                let route = Route {
                    declaration,
                    reach,
                    key: mount.key(),
                };
                if routes.insert(path.clone(), route).is_some() {
                    return Err(Refused::DuplicatePath(path));
                }
            }
        }
        apps::check(&self.apps, &self.mounts)?;
        let openworks = Openworks {
            host: self.host,
            routes,
            hooks: self.hooks,
            extensions: self.extensions,
            approvals: self.approvals,
            prints: self.prints,
            rights: self.rights,
            apps: self.apps,
        };
        openworks.check().map_err(Refused::Unscoped)?;
        Ok(openworks)
    }
}

/// The router over every mounted operation, on one host.
pub struct Openworks<H> {
    host: H,
    routes: HashMap<String, Route>,
    hooks: Vec<Box<dyn Hook>>,
    extensions: Vec<&'static Extension>,
    approvals: Vec<Approval>,
    prints: Vec<Print>,
    rights: Vec<Right>,
    apps: Vec<App>,
}

impl<H: Host> Openworks<H> {
    /// A builder with the core's mounts.
    #[expect(clippy::new_ret_no_self, reason = "the builder is the way in")]
    pub fn new(host: H) -> Builder<H> {
        Builder {
            host,
            mounts: mounts(),
            hooks: Vec::new(),
            extensions: Vec::new(),
            approvals: Vec::new(),
            prints: Vec::new(),
            rights: Right::CORE.to_vec(),
            apps: crate::APPS.to_vec(),
        }
    }

    /// The approval kinds the packs bring.
    pub fn approvals(&self) -> &[Approval] {
        &self.approvals
    }

    /// The print templates the packs bring.
    pub fn prints(&self) -> &[Print] {
        &self.prints
    }

    /// Every phone app, the core's first.
    pub fn apps(&self) -> &[App] {
        &self.apps
    }

    /// What a read of `path` gets, if it is under an app's path.
    pub fn app(&self, path: &str) -> Option<Served> {
        apps::serve(&self.apps, path)
    }

    /// The `OpenAPI` document: every route with the word it needs, every record with its typed `ext`.
    pub fn openapi(&self) -> String {
        json::openapi(&self.routes, &self.extensions)
    }

    /// Every mounted operation an assistant is offered, by path: a read is a tool, a write a proposal.
    pub fn tools(&self) -> Vec<Tool> {
        let mut tools: Vec<Tool> = self
            .routes
            .iter()
            .filter(|(_, route)| route.reach != Reach::Off && route.declaration.offer() != Offer::ByHand)
            .map(|(path, route)| Tool {
                name: path.trim_start_matches('/').replace('/', "_"),
                path: path.clone(),
                needs: route.declaration.needs(),
                offer: route.declaration.offer(),
            })
            .collect();
        tools.sort_by(|one, other| one.path.cmp(&other.path));
        tools
    }

    /// Runs every migration in one transaction.
    pub fn migrate(&self) -> Result<(), Fail> {
        self.host.transact(&mut |tx| openworks_db::migrate(tx))
    }

    /// Runs every due job for every org, each job in one transaction; running it twice does what once did.
    pub fn run_due(&self, now: i64) -> Result<(), Fail> {
        for job in due::JOBS {
            self.host.transact(&mut |tx| {
                for row in tx.run(openworks_db::orgs::ALL, &[])? {
                    if let Some(Value::Text(org)) = row.first() {
                        let mut declared = Declared::new(&mut *tx, job.queries);
                        (job.run)(&Id(org.clone()), &mut declared, now)?;
                    }
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Every compiled query that touches a `works` table names `org_id`, else the ones that do not.
    pub fn check(&self) -> Result<(), Vec<&'static str>> {
        let compiled = self
            .routes
            .values()
            .flat_map(|route| route.declaration.queries().iter().copied())
            .chain(
                self.extensions
                    .iter()
                    .flat_map(|extension| extension.queries.iter().copied()),
            )
            .chain(due::JOBS.iter().flat_map(|job| job.queries.iter().copied()))
            .chain(crate::notifications::SYNC.iter().copied())
            .chain([
                openworks_db::AUDIT,
                openworks_db::EVENT,
                openworks_db::orgs::ALL,
                openworks_db::idempotency::FIND,
                openworks_db::idempotency::SAVE,
                openworks_db::members::FIND,
                openworks_db::members::TIE,
                openworks_db::rights::GIVEN,
                openworks_db::series::NEXT,
            ]);
        let unscoped = openworks_db::unscoped(compiled);
        if unscoped.is_empty() { Ok(()) } else { Err(unscoped) }
    }

    /// Answers a request: signs the caller in as a member, checks reach and the needed word, runs the operation.
    pub fn handle(&self, request: &Request) -> Response {
        self.respond(request, None)
    }

    fn respond(&self, request: &Request, via: Option<Via>) -> Response {
        let Some(route) = self.routes.get(&request.path) else {
            return answer(404, "no such operation");
        };
        if route.reach == Reach::Off {
            return answer(404, "no such operation");
        }
        if request.body.len() > TEXT_LIMIT && !route.declaration.queries().contains(&openworks_db::attachments::ADD) {
            return answer(413, &format!("a text body holds at most {TEXT_LIMIT} bytes"));
        }
        let Some(mut caller) = self.host.who(&request.credential) else {
            return answer(401, "sign in");
        };
        caller.via = via.unwrap_or(caller.via);
        match self.call(
            *route,
            &|tx| self.sign_in(tx, &caller),
            &request.body,
            request.idempotency_key.as_deref(),
        ) {
            Ok(body) => Response { status: 200, body },
            Err(fail) => answer(status(&fail), &fail.to_string()),
        }
    }

    pub(crate) fn as_host(
        &self,
        by: Id,
        org: Id,
        declaration: &'static Declaration,
        key: &'static str,
        body: &str,
    ) -> Result<String, Fail> {
        let who = Who {
            person: by,
            org,
            role: Role::Owner,
            rights: Rights::resolve(Role::Owner, &self.rights, &[], &|_| true),
            via: Via::Person,
        };
        let route = Route {
            declaration,
            reach: Reach::Org,
            key,
        };
        self.call(route, &|_| Ok(who.clone()), body, None)
    }

    fn sign_in(&self, tx: &mut dyn Tx, caller: &Caller) -> Result<Who, Fail> {
        let (role, rights, tied) = rights::member(tx, caller, &self.rights, &|right| self.host.keeps(caller, right))?;
        let who = Who {
            person: caller.person.clone(),
            org: caller.org.clone(),
            role,
            rights,
            via: caller.via,
        };
        if tied {
            self.trail(tx, &self.change(&who, "orgs.join".to_owned(), &caller.email))?;
        }
        Ok(who)
    }

    fn call(
        &self,
        route: Route,
        sign: &dyn Fn(&mut dyn Tx) -> Result<Who, Fail>,
        body: &str,
        key: Option<&str>,
    ) -> Result<String, Fail> {
        let declaration = route.declaration;
        let key = idempotency::create_key(declaration.kind(), key)?;
        let changes = matches!(declaration.kind(), Kind::Write | Kind::Create);
        let mut answered = None;
        let mut committed = Vec::new();
        self.host.transact(&mut |tx| {
            committed = Vec::new();
            let who = sign(tx)?;
            if who.holds(declaration.needs()).is_none() {
                return Err(Fail::Needs(declaration.needs()));
            }
            let operation = format!("{}.{}", route.key, declaration.name());
            let mut change = self.change(&who, operation.clone(), body);
            answered = key
                .map(|key| idempotency::replay(tx, &change, key))
                .transpose()?
                .flatten();
            if answered.is_some() {
                return Ok(());
            }
            let kept = RefCell::new(Vec::new());
            let call = Call {
                who: &who,
                body,
                at: change.at,
                fresh: &|| self.host.id(),
                files: self.host.files(),
                approvals: &self.approvals,
                rights: &self.rights,
                operation: &operation,
                kept: &|version| kept.borrow_mut().push(version),
            };
            let answer = self.run(declaration, &call, tx, &mut change.body)?;
            change.kept = kept.take();
            if changes {
                self.trail(tx, &change)?;
                if let Some(key) = key {
                    idempotency::keep(tx, &change, key, &answer)?;
                }
                committed = self.with_notifications(&call, tx, change)?;
            }
            answered = Some(answer);
            Ok(())
        })?;
        for change in &committed {
            self.after_commit(change);
        }
        answered.ok_or_else(|| Fail::Store("the transaction ran no work".to_owned()))
    }

    fn change(&self, who: &Who, operation: String, body: &str) -> Change {
        Change {
            org: who.org.clone(),
            person: who.person.clone(),
            operation,
            body: body.to_owned(),
            at: self.host.now(),
            kept: Vec::new(),
        }
    }

    fn run(&self, declaration: &Declaration, call: &Call, tx: &mut dyn Tx, event: &mut String) -> Result<String, Fail> {
        let queries = declaration.queries();
        match declaration.handler() {
            Handler::Closed(run) => run(call.who, call.body),
            Handler::Store(run) => {
                let sent = Sent {
                    files: call.files,
                    body: call.body,
                    stored: Cell::new(false),
                };
                let mut declared = Declared::new(tx, queries);
                let answer = run(&Call { files: &sent, ..*call }, &mut declared);
                if let Some(file) = declared.stored.filter(|_| sent.stored.get()) {
                    *event = file;
                }
                answer
            }
            Handler::List(record, run) => {
                let records = run(call.who, &mut Declared::new(&mut *tx, queries), call.body)?;
                let ids: Vec<Id> = records.iter().map(|record| record.id.clone()).collect();
                let mut extended = Vec::new();
                for extension in self.extensions.iter().filter(|extension| extension.record == record) {
                    let queries = extension.queries;
                    extended.push((
                        *extension,
                        (extension.extend)(call.who, &mut Declared::new(&mut *tx, queries), &ids)?,
                    ));
                }
                Ok(json::page(&records, &extended))
            }
        }
    }

    fn with_notifications(&self, call: &Call, tx: &mut dyn Tx, change: Change) -> Result<Vec<Change>, Fail> {
        let queries = crate::notifications::SYNC;
        let items = crate::notifications::sync(call, &mut Declared::new(&mut *tx, queries))?;
        let mut changes = Vec::with_capacity(items.len() + 1);
        for body in items {
            let item = Change {
                operation: "notifications.add".to_owned(),
                body,
                kept: Vec::new(),
                ..change.clone()
            };
            self.trail(tx, &item)?;
            changes.push(item);
        }
        changes.insert(0, change);
        for change in &changes {
            for hook in &self.hooks {
                hook.before_commit(change)?;
            }
        }
        Ok(changes)
    }

    fn after_commit(&self, change: &Change) {
        for hook in &self.hooks {
            for _ in 0..AFTER_COMMIT_ATTEMPTS {
                if hook.after_commit(change).is_ok() {
                    break;
                }
            }
        }
    }

    fn trail(&self, tx: &mut dyn Tx, change: &Change) -> Result<(), Fail> {
        let org = Value::Text(change.org.0.clone());
        let operation = Value::Text(change.operation.clone());
        let at = Value::Int(change.at);
        tx.run(
            openworks_db::AUDIT,
            &[
                Value::Text(self.host.id().0),
                org.clone(),
                Value::Text(change.person.0.clone()),
                operation.clone(),
                at.clone(),
            ],
        )?;
        tx.run(
            openworks_db::EVENT,
            &[
                Value::Text(self.host.id().0),
                org,
                operation,
                Value::Text(change.body.clone()),
                at,
            ],
        )?;
        Ok(())
    }
}

/// Every area's mount, in area-name order.
pub fn mounts() -> Vec<Mount> {
    crate::AREAS.iter().map(|mount| mount()).collect()
}

/// The email in `text`, trimmed and lowercased, if it reads as one.
pub fn address(text: &str) -> Result<String, Fail> {
    let email = text.trim().to_lowercase();
    if email.contains('@') && !email.contains(char::is_whitespace) {
        Ok(email)
    } else {
        Err(Fail::Invalid(format!("not an email: {email}")))
    }
}

struct Sent<'a> {
    files: &'a dyn Files,
    body: &'a str,
    stored: Cell<bool>,
}

impl Files for Sent<'_> {
    fn put(&self, key: &str, bytes: &[u8]) -> Result<(), Fail> {
        let sent = bytes.is_empty() || self.body.as_bytes().windows(bytes.len()).any(|window| window == bytes);
        self.stored.set(self.stored.get() || sent);
        self.files.put(key, bytes)
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, Fail> {
        self.files.get(key)
    }
}

struct Declared<'a> {
    tx: &'a mut dyn Tx,
    queries: &'static [&'static str],
    stored: Option<String>,
}

impl<'a> Declared<'a> {
    fn new(tx: &'a mut dyn Tx, queries: &'static [&'static str]) -> Self {
        Self {
            tx,
            queries,
            stored: None,
        }
    }
}

impl Tx for Declared<'_> {
    fn run(&mut self, sql: &'static str, params: &[Value]) -> Result<Vec<Row>, Fail> {
        if !self.queries.contains(&sql) {
            return Err(Fail::Undeclared(sql));
        }
        let rows = self.tx.run(sql, params)?;
        if sql == openworks_db::attachments::ADD {
            self.stored = Some(json::stored_file(params));
        }
        Ok(rows)
    }
}

fn status(fail: &Fail) -> u16 {
    match fail {
        Fail::NotFound => 404,
        Fail::NotMember | Fail::Needs(_) => 403,
        Fail::Invalid(_) => 400,
        Fail::Stale(_) => 409,
        Fail::Undeclared(_) | Fail::Store(_) => 500,
    }
}

fn answer(status: u16, body: &str) -> Response {
    Response {
        status,
        body: body.to_owned(),
    }
}
