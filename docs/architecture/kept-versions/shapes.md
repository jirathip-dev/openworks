# Shapes and boundaries

The table, the field document, each record's fields, the types, the keeper, the operations, and which module may call which. Why: [`adr.md`](adr.md). Rust and SQL here are sketches of the shape, not the final spelling.

## The table

One new migration, the next free number after `migrations/0019_report_weather_clock_and_overlap.sql`.

```sql
create table if not exists works.record_versions (
    org_id text not null references works.orgs (org_id),
    record text not null,
    record_id text not null,
    number bigint not null check (number > 0),
    person_id text,
    operation text,
    at bigint,
    restores bigint,
    fields text not null,
    primary key (org_id, record, record_id, number),
    check ((person_id is null) = (operation is null) and (person_id is null) = (at is null))
);

alter table works.jobs add column if not exists version bigint not null default 1 check (version > 0)
```

| Column | Holds |
|---|---|
| `record` | the record kind as its reads name it: `daily_reports`, `jobs` |
| `number` | the record's `version` after the save this row keeps |
| `person_id`, `operation`, `at` | who saved, through which operation (`daily_reports.set-hours`), when; all three null on a baseline |
| `restores` | on a rollback, the number it restored |
| `fields` | the record's full values, as the document below |

There is no foreign key to the record: the kind names the table. The primary key is the second net under the bump: two writes can never keep the same number.

The table joins `TABLES` in `crates/openworks-db/src/schema.rs`, and `jobs` gains `version` there, so exports carry both.

## The field document

A version's values are a sorted list of fields, one line each:

```text
hours/ada/t1/regular<tab>800
hours/bo/t2/regular<tab>400
issues/1<tab>Gate locked until 09:00
photos/f31<tab>t1
progress/t1<tab>40
status<tab>submitted
weather/07:00/condition<tab>clear
weather/07:00/ends<tab>12:00
```

- A field's name is its parts joined by `/`: what it is, then the keys of its row. A value is text; a number is written in digits.
- A field that is null, or a row that is not there, has no line. The diff shows it as null.
- A `%`, `/`, tab or line break inside a part, and a `%` or line break inside a value, is percent-escaped, so any id and any text round-trips. A test holds that.

## Each record's fields

Fields that never change after the record is created (a report's job, day and number; a job's project) are not kept.

**`daily_reports`**

| Field | Value | A rollback |
|---|---|---|
| `hours/<worker>/<task>/<kind>` | hundredths of an hour | restores |
| `progress/<task>` | percent | restores |
| `weather/<starts>/ends`, `weather/<starts>/condition` | `HH:MM`, text | restores |
| `issues/<line>` | the issue | restores |
| `photos/<attachment>` | the task | restores (the reference; the file is never touched) |
| `status`, `void_reason` | as stored | leaves: only a step moves them |

**`jobs`**

| Field | A rollback |
|---|---|
| `at_site`, `base_date`, `work_days`, `remark` | restores |
| `planned_start`, `planned_end` | restores, as a `reschedule` |
| `actual_start` | restores, as `record actual dates` |
| `status`, `number`, `actual_end`, `finished_at` | leaves: only a step moves them |

## Core types

A new file in the core crate, collected like its neighbours. Pure: no SQL, no record named.

```rust
/// A record's full values at one version: every field by name, in order; a field that is not there is null.
pub struct Fields(BTreeMap<String, String>);

impl Fields {
    /// The fields a stored document holds, if it is one.
    pub fn parse(document: &str) -> Option<Self>;
    /// Adds a field from its name's parts and its value.
    pub fn set(&mut self, parts: &[&str], value: &str);
    /// The value of the field with this name.
    pub fn get(&self, field: &str) -> Option<&str>;
}

impl fmt::Display for Fields { /* the stored document */ }

/// One field whose value differs between two versions.
pub struct Changed { pub field: String, pub old: Option<String>, pub new: Option<String> }

/// Every field whose value differs, by name.
pub fn diff(old: &Fields, new: &Fields) -> Vec<Changed>;

/// One version a write kept, as a hook sees it; `prior` is empty for a record just created.
pub struct Version { pub record: &'static str, pub id: Id, pub number: i64, pub prior: Fields, pub fields: Fields }
```

Three existing types grow:

```rust
pub enum Fail { /* ... */ Stale(i64) }                 // the version the record is at; the router answers 409
pub struct Change { /* ... */ pub kept: Vec<Version> } // empty for a write that keeps nothing
pub struct Call<'a> { /* ... */ pub operation: &'a str, pub kept: &'a dyn Fn(Version) }
```

## Queries

A new file `versions` in the database crate's queries folder:

| Query | Does |
|---|---|
| `LIST` | a record's versions by number: number, who, operation, when, restores |
| `GET` | one version's fields |
| `LATEST` | the latest version's number and fields |
| `KEEP` | adds a row |
| `FORGET` | removes a discarded draft's rows |

Each kept record's own queries file gains two:

```rust
/// Moves a report to its next version and holds its row; answers the new version.
pub const BUMP: &str = "update works.daily_reports set version = version + 1 where org_id = $1 and report_id = $2 returning version";

/// Reads a report's fields: a name, up to three keys and a value a row.
pub const SNAPSHOT: &str = "select 'status', null, null, null, status from works.daily_reports where org_id = $1 and report_id = $2 union all select 'hours', worker_id, task_id, kind_key, cast(hours as text) from works.report_hours where org_id = $1 and report_id = $2 union all ...";
```

`EDIT` goes, and `MOVE` stops adding one: only `BUMP` moves a version.

## The keeper

Beside `crates/openworks/src/router/series.rs`, and used the way `Series` is: a constant in the area file, a method called with the call and the transaction.

```rust
/// A record kind that keeps its versions.
pub(crate) struct Kept {
    pub record: &'static str,
    pub bump: &'static str,
    pub snapshot: &'static str,
    pub steps: &'static [&'static str],
    pub restore: fn(&Call, &mut dyn Tx, &str, &Fields) -> Result<(), Fail>,
}

/// What a write knows of the record it changes.
pub(crate) enum Basis {
    /// It creates the record: version 1.
    New,
    /// It replaces entered values and names the version its caller read.
    Edit(i64),
    /// It moves a status or adds a line, and replaces nothing.
    Step,
}

impl Kept {
    /// Runs `work` as the record's next version; answers its number.
    pub(crate) fn keep(&self, call: &Call, tx: &mut dyn Tx, id: &str, basis: Basis, work: &mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<i64, Fail>;
    /// The record's versions, as records of kind `record_versions`.
    pub(crate) fn list(&self, who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Vec<Record>, Fail>;
    /// What differs between two versions, as records of kind `version_changes`; no `from` compares with nothing.
    pub(crate) fn diff(&self, who: &Who, tx: &mut dyn Tx, id: &str, from: Option<i64>, to: i64) -> Result<Vec<Record>, Fail>;
    /// Writes back what was entered at version `to` as the next version; answers the id.
    pub(crate) fn rollback(&self, call: &Call, tx: &mut dyn Tx, id: &str, read: i64, to: i64) -> Result<String, Fail>;
}

/// The id and the version read that an edit's first line names.
pub(crate) fn read(line: &str) -> Result<(&str, i64), Fail>;
```

What `keep` does, in order (the statechart in the README draws it):

1. `New`: run `work`, snapshot, keep as number 1. Done.
2. Otherwise run the record's `BUMP`. No row: not found. The answer is the new number `n`.
3. `Edit(read)` with `read + 1 != n`: `Fail::Stale(n - 1)`.
4. Read `LATEST`. None: snapshot the record as found and keep it as the baseline, number `n - 1`. Either way these fields are `prior`.
5. Run `work`.
6. Snapshot, keep as number `n` with `call.who`, `call.at`, `call.operation`.
7. Hand `Version { record, id, number: n, prior, fields }` to `call.kept`. The router puts what it was handed into `Change.kept` before the hooks run, and clears it when the host runs the transaction again.

## Operations

Three per record, in one new area file per record (report versions, job versions), mounted under the record's own prefix and key.

| Path | Declared | Body | Answers |
|---|---|---|---|
| `/daily-reports/versions`, `/jobs/versions` | list, needs Read | the id | records of kind `record_versions`: `number`, `by`, `at`, `operation`, `restores` |
| `/daily-reports/diff`, `/jobs/diff` | list, needs Read | `id`, `from` (may be empty), `to` lines | records of kind `version_changes`: the field as `id`, `old`, `new`, and `step` (1 where a rollback leaves the field) |
| `/daily-reports/rollback`, `/jobs/rollback` | write, needs Write | the id and version read, then the version to restore | the id |

Each runs the record's own reach check first (`report` or `job` with the word), so a Member reads and rolls back only on their own projects. The reads are assistant tools and the rollback is a proposal a person confirms, like every other read and write; nothing in a version is a contact or a file.

Operations whose first line becomes `<id><tab><version>`: `/daily-reports/set-hours`, `set-progress`, `set-weather`, `set-issues`; `/jobs/save`, `/jobs/reschedule`. A line with no version is refused as invalid (400).

Kept as `Basis::Step`, body unchanged: a report's `submit`, `approve`, `reopen`, `void`, `restore`, `photo-add`; a job's `open`, `finish`, `reopen`, `cancel`, and the opens and un-wins a project's stage move makes. Kept as `Basis::New`: a report's `save` when it starts one.

Every kept operation also declares the keeper's queries (the record's `BUMP` and `SNAPSHOT`, `versions::LATEST`, `versions::KEEP`).

## Which module may call which

The layers do not change: core, then db, then app, then server; packs over core only.

| Module | Holds | May call |
|---|---|---|
| core, version file | `Fields`, `Changed`, `diff`, `Version` | nothing |
| db, versions queries | the five queries, the migration | nothing |
| db, reports and jobs queries | each record's `BUMP` and `SNAPSHOT` | nothing |
| app, the keeper (in the router folder) | `Kept`, `Basis`, `keep`, `list`, `diff`, `rollback`, `read` | core, the db versions queries; a record only through its `Kept` |
| app, report versions and job versions areas | the record's `Kept`, `restore`, three operations, a mount | the keeper, their own record's area and queries |
| app, reports and jobs areas | their writes, wrapped | the keeper, through their record's `Kept` |
| app, the router | fills `Call.operation` and `Call.kept`, moves the kept versions into `Change`, maps `Stale` to 409 | as today |
| a pack | hooks reading `Change.kept`; its own query over `works.record_versions` | core only |

Only the keeper runs `BUMP`, `KEEP` or `LATEST`. An area never writes a version row or a version number itself.

## Tests that hold it

- A new test file for versions in the app crate, on the memory host through the real routes: N saves list N versions with who and when; each version's prior is the one before; a diff names each changed field with old and new; a rollback adds a version, restores the entered values, leaves the status, and the versions between stay listed; a stale edit and a stale rollback get 409 and change nothing; an edit with no version gets 400; a Viewer lists and diffs and is refused a rollback; another org gets 404; a hook receives the same `kept` shape for a save and for a rollback, and its refusal undoes a rollback whole.
- The enforcing test in the same file: every mounted operation whose queries change a kept table declares `versions::KEEP`. It lists each kept record's tables, one line a record.
- In the core crate: the document round-trips any text; `diff` on equal, added, removed and changed fields.
- In the server crate, on Postgres: the migration runs twice; two connections edit one report at once and the second gets 409; a record that predates the table gets its baseline.
