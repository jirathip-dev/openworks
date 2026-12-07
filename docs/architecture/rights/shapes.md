# Shapes

The schema, the types, how a right resolves, the statechart, which operation needs what and which module may call which. Why: [`adr.md`](adr.md). Rust and SQL here are sketches of the shape, not the final spelling.

## How a right resolves

Four facts about a person, read in the request's own transaction, and one question to the host:

```mermaid
flowchart TD
    A["the member row, its company role"] --> B{role}
    B -- viewer --> N[holds no right]
    B -- owner --> O[every declared right]
    B -- manager --> M["the core's three, plus what was given"]
    B -- member --> G[what was given]
    T["their worker's team, its team_rights"] --> GV[given]
    X["their own extras, member_rights"] --> GV
    GV --> M
    GV --> G
    O --> K{host keeps it?}
    M --> K
    G --> K
    K -- no --> N
    K -- yes --> H[held]
    H --> S{"a Member, and the record is a project's?"}
    S -- no --> Y[reaches it]
    S -- yes --> P{"a member of that project?"}
    P -- yes --> Y
    P -- no --> Z["404, as for a project they cannot read"]
```

Nothing else is read: not the project role, not the worker's title or active mark, not who is asking through an assistant.

| Role | Read | Write | Plan, Approve | Equipment | a pack's right | Members, Settings |
|---|---|---|---|---|---|---|
| Owner | all | all | all | all | all | all |
| Manager | all | all | all | all | if given: all | |
| Member | own | own | if given: own | if given: all | if given: own | |
| Viewer | all | | | | | |

"own" is the projects the person is a member of. Equipment is "all" for a Member because a booking is the equipment's record, not a project's (decision 8).

## The schema

One migration, the next free number (0020 at `5ed9170`):

```sql
create table if not exists works.team_rights (
    org_id text not null,
    team_id text not null,
    right_key text not null,
    primary key (org_id, team_id, right_key),
    foreign key (org_id, team_id) references works.teams (org_id, team_id)
);

create table if not exists works.member_rights (
    org_id text not null,
    email text not null,
    right_key text not null,
    primary key (org_id, email, right_key),
    foreign key (org_id, email) references works.members (org_id, email) on delete cascade
);

alter table works.approvals add column if not exists project_id text;
```

- `right_key` is `plan`, `approve`, `equipment`, or a pack's `<pack>.<name>`. It has no foreign key: the list of rights is code.
- An extra is keyed by email, as a member is, so it can be given before the person first signs in and goes when the member is removed.
- No column says allow or deny, and none will: the schema test fails a third column on either table.
- `approvals.project_id` is slice 5: null for an approval that belongs to no project.

What a person was given, one query at sign-in:

```sql
select t.right_key from works.team_rights t
  join works.workers w on w.org_id = t.org_id and w.team_id = t.team_id
 where t.org_id = $1 and w.person_id = $2
union
select r.right_key from works.member_rights r
  join works.members m on m.org_id = r.org_id and m.email = r.email
 where r.org_id = $1 and m.person_id = $2
```

The other queries: a team's rights, every team's and person's rights for the Owner's list, and an insert (`on conflict do nothing`) and a delete for each table.

## The types

```rust
/// One of the four words a company role grants.
pub enum Word { Read, Write, Members, Settings }

/// A named right: one of the core's three, or one a pack declares under its own key.
pub enum Right { Plan, Approve, Equipment, Pack(&'static str) }

impl Right {
    pub const CORE: [Self; 3] = [Self::Plan, Self::Approve, Self::Equipment];
    pub const fn key(self) -> &'static str;
}

/// What an operation needs of its caller: a word of their role, or a right.
pub enum Needs { Word(Word), Right(Right) }

impl Needs { pub const fn name(self) -> &'static str; }
impl From<Word> for Needs {}
impl From<Right> for Needs {}

impl Role {
    /// The role table: how far this role holds the word, if at all.
    pub const fn grants(self, word: Word) -> Option<Scope>;
    /// Whether this role holds the right with nothing given: an Owner every right, a Manager the core's.
    pub const fn holds(self, right: Right) -> bool;
}

/// The rights a person holds. Only `resolve` builds one.
pub struct Rights(Vec<Right>);

impl Rights {
    /// Of the declared rights, those the role holds or the given keys name, less what `keeps` drops; none for a Viewer.
    pub fn resolve(role: Role, declared: &[Right], given: &[String], keeps: &dyn Fn(Right) -> bool) -> Self;
    pub fn holds(&self, right: Right) -> bool;
    pub fn iter(&self) -> impl Iterator<Item = Right>;
}

pub struct Who { pub person: Id, pub org: Id, pub role: Role, pub rights: Rights, pub via: Via }

impl Who {
    /// How far the caller holds what an operation needs, if at all.
    pub fn holds(&self, needs: impl Into<Needs>) -> Option<Scope>;
}

/// Whether a worker save changes the rights someone holds: the user tied to it and its team's rights, before and after.
pub fn regrants(before: (Option<&Id>, &[String]), after: (Option<&Id>, &[String])) -> bool;
```

`resolve` walks `declared`, so `keeps` is called only with a right the person already holds and its answer can only drop one. `given` holds stored keys; a key that names no declared right matches nothing.

What changes on types that exist:

| Item | Change |
|---|---|
| `Word::Approve` | deleted; `Word::ALL` has four |
| `Declaration::needs()` and the five constructors | take and return `Needs` |
| `read!`, `list!`, `write!`, `create!`, `closed!` | `needs: Read` as today, or `right: <a Right>` |
| `Declaration::offer()` | unchanged rule: Members and Settings are by hand |
| `Approval.needs` | a `Right`; the core's job order kind and a company's own kinds need `Right::Approve` |
| `Fail::Needs` | carries `Needs`; reads `needs plan`, `needs example.handover` |
| `Pack` | gains `rights: Vec<Right>` |
| `Call` | gains `rights: &[Right]`, every declared right, beside `approvals` |
| `Host` | gains `fn keeps(&self, caller: &Caller, right: Right) -> bool`, `true` unless the host says otherwise |
| `Refused` | gains `UndeclaredRight` and `DuplicateRight`, each with the key |
| `Tool.needs` | a `Needs` |
| `reaching` in the projects area | returns `Result`: `Fail::Needs` when the caller does not hold the need |

## A grant

```mermaid
stateDiagram-v2
    [*] --> not_given
    not_given --> given: give, by an Owner (the trail's rights.give row names holder and right)
    given --> not_given: take, by an Owner (the trail's rights.take row)
    given --> given: give again (no new row)
    not_given --> not_given: take again (no row to remove)
    given --> [*]: an extra, when an Owner removes the member (the trail's orgs.remove-member row)
```

There is no third state. A person is in a team's `given` set through their worker record; moving it is a `workers.save` in the trail, by an Owner when `regrants` says it changes what they hold.

## The operations

The new `/rights` area:

| Operation | Kind | Needs | Body | Answer |
|---|---|---|---|---|
| `mine` | closed | Read | | the caller's role, then a held right's key a line |
| `list` | read | Read | | every declared right's key, a line each |
| `held` | read | Members | | `team <team id> <right>` and `person <email> <right>` lines |
| `give` | write | Members | `team <team id> <right>` or `person <email> <right>` | the same line |
| `take` | write | Members | the same | the same line |

`give` refuses a right that is not declared, a team that does not exist and an email that is no member.

What the existing operations need (slice 4, and slice 5 for approvals). Every read keeps Read; an operation not named keeps its word.

| Area | stays Write | Plan | Equipment | Approve |
|---|---|---|---|---|
| clients, sites | | save, deactivate, sync | | |
| projects | | save, move-stage, link, members-save, archive | | |
| jobs | | save, reschedule, open, finish, reopen, cancel | | |
| tasks | | save, archive, restore | | |
| plans | | groups-save, restore-version, templates-save, replace-from-template | | |
| seats | | save, set-days | | |
| workers, teams | | save, set-active | | |
| job orders | | save, issue | | |
| equipment | | need | save, book, fill, cancel | |
| reports | save, set-hours, set-progress, set-weather, set-issues, photo-add, submit, discard | | | approve, reopen, void, restore |
| files | attach | | | |
| approvals | request, decide | | | |

- `approvals/decide` is declared Write and checks the kind's right in its body, as it checks the kind's word today: `needs approve` for a company's kind, `needs example.handover` for that pack's. A caller whose reach is "own" decides only an approval whose project they are on. `request` takes an optional project and the job order's issue passes its own.
- `approvals/pending`, `approvals/recent` and Today's approvals take the same scope clause as projects.
- `equipment/needs` and `equipment/timeline` show every job to a caller who holds Equipment.
- `workers/save` also needs Members when `regrants` is true.
- Today offers an open seat or a clash to a caller who holds Plan, a submitted report to one who holds Approve.

## Module boundaries

| Module | Holds | May call | Must not |
|---|---|---|---|
| core, a new right.rs beside `crates/openworks-core/src/who.rs` | `Right`, `Needs`, `Rights`, `regrants` | nothing | read a table; know a pack's key |
| core, `who.rs` | `Word`, `Role`, `Scope`, `Who` and the role table | the above | |
| db, a new queries file and the migration | the two tables and their queries | core | |
| app, the router | sign-in reads the role and the given keys and calls `Rights::resolve` with `Host::keeps`; the host's own entry point resolves an Owner's; refuses the declared need; `build()` checks declared rights | core, db | name an area |
| app, a new rights area | `mine`, `list`, `held`, `give`, `take`: the only writer of the two tables | core, db | |
| app, the workers area | reads a team's rights to ask `regrants` | core, db | write a right |
| app, every other area | `who.holds(…)` and the scope helpers `project`, `job`, `report`, `order` | core, db | read the two tables; build a `Rights`; compare `who.role` to decide a right |
| a pack | declares rights, requires them, asks `who.holds(…)` and honours an "own" answer on its own records | core | name a core right's key as its own |
| a host | `keeps` | the app | reach the two tables around the operations |

Two of these have an enforcer today: the layers (`.drover/arch.toml`) and `build()`. The rest are held by the tests in the [README](README.md): an area that decides by `who.role` fails the per-layer tests for a Member who was given the right.
