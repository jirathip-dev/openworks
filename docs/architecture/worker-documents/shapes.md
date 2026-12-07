# Shapes

The tables, the core types, the operations and their answers, the web types, and which module may call which. Why: [`adr.md`](adr.md). States: [`statechart.md`](statechart.md). Rust, SQL and TypeScript here are sketches of the shape, not the final spelling.

## Tables

One migration, numbered after the last one on the integration branch when the build starts. Ids are text, times are milliseconds, days are `YYYY-MM-DD` text, as in every other table.

```sql
create table if not exists works.document_types (
    org_id text not null references works.orgs (org_id),
    type_key text not null,
    name text not null,
    sort bigint not null,
    primary key (org_id, type_key)
);

create table if not exists works.worker_documents (
    org_id text not null references works.orgs (org_id),
    document_id text not null,
    worker_id text not null,
    type_key text not null,
    attachment_id text not null,
    expires_on text,
    replaces text,
    added_by text not null,
    added_at bigint not null,
    primary key (org_id, document_id),
    unique (org_id, attachment_id),
    unique (org_id, replaces),
    unique (org_id, worker_id, type_key, document_id),
    check (replaces <> document_id),
    foreign key (org_id, worker_id) references works.workers (org_id, worker_id),
    foreign key (org_id, type_key) references works.document_types (org_id, type_key),
    foreign key (org_id, attachment_id) references works.attachments (org_id, attachment_id),
    foreign key (org_id, worker_id, type_key, replaces)
        references works.worker_documents (org_id, worker_id, type_key, document_id)
);

create unique index if not exists worker_documents_first
    on works.worker_documents (org_id, worker_id, type_key) where replaces is null;

create table if not exists works.required_documents (
    org_id text not null references works.orgs (org_id),
    job_id text not null,
    title text not null default '',
    type_key text not null,
    primary key (org_id, job_id, title, type_key),
    foreign key (org_id, job_id) references works.jobs (org_id, job_id),
    foreign key (org_id, type_key) references works.document_types (org_id, type_key)
)
```

What each constraint on `worker_documents` holds:

| Constraint | Holds |
|---|---|
| `unique (org_id, replaces)` | a row is replaced at most once: the chain never forks |
| the index where `replaces is null` | a worker has one first document per type: one chain per worker and type |
| the four-column foreign key | a replacement has the worker and the type of the row it replaces |
| `unique (org_id, attachment_id)` | every version has its own file: no row shares or copies one |
| no update or delete query in the queries file | a kept row stays as it was written |

Rows are only inserted and a row can only name one that already exists, so the chain has no loop. Together: per worker and type, the rows are one line from the first document to the current one.

`title` is a seat's title, matched as written; the empty title means every seat of the job. `added_by` is the person who made the call. `expires_on` is null for a document that does not run out.

## Queries

Three files in the collected queries folder, one per table. The ones with a shape worth fixing:

```sql
-- CURRENT: one document, only while nothing replaces it
select d.document_id, d.worker_id, d.type_key from works.worker_documents d
where d.org_id = $1 and d.document_id = $2
  and not exists (select 1 from works.worker_documents n where n.org_id = d.org_id and n.replaces = d.document_id)

-- HELD: a worker's current documents, with their file and how many rows came before
select d.document_id, d.worker_id, d.type_key, a.name, a.size, d.expires_on, d.added_by, d.added_at,
       (select count(*) from works.worker_documents e
         where e.org_id = d.org_id and e.worker_id = d.worker_id and e.type_key = d.type_key) - 1
from works.worker_documents d
join works.attachments a on a.org_id = d.org_id and a.attachment_id = d.attachment_id
where d.org_id = $1 and d.worker_id = $2 and not exists (… as CURRENT …)

-- EARLIER: the replaced documents of a worker and type, each with the row that replaced it, newest first
select o.document_id, a.name, a.size, o.expires_on, o.added_by, o.added_at, n.added_by, n.added_at
from works.worker_documents o
join works.worker_documents n on n.org_id = o.org_id and n.replaces = o.document_id
join works.attachments a on a.org_id = o.org_id and a.attachment_id = o.attachment_id
where o.org_id = $1 and o.worker_id = $2 and o.type_key = $3
order by n.added_at desc, o.document_id
```

`OF_JOB` reads the seated workers of a job with their current documents (seat, title, worker, document, type, expiry), one row per pair, and one row with nulls for a seated worker who holds none. The database answers rows and which one is current. It never answers a standing: it has no "today".

## Core types

A new file in the core, plus one word and one function.

```rust
/// When a held document stops counting.
pub enum Expiry {
    Never,
    On(Date),
}

/// How a worker stands on one document type on a day.
pub enum Standing {
    Valid,
    Expired,
    Missing,
}

impl Standing {
    /// The standing of what a worker holds of a type, if anything, on `today`: expired from the expiry day on.
    pub fn of(held: Option<Expiry>, today: Date) -> Self;

    /// Whether a seat is valid: every type it needs stands valid.
    pub fn all_valid(standings: &[Self]) -> bool;

    /// The standing as a read names it: `valid`, `expired` or `missing`.
    pub const fn name(self) -> &'static str;
}
```

```rust
pub enum Word { Read, Write, Approve, Members, Settings, Documents }
```

| Role | read | write | approve | members | settings | documents |
|---|---|---|---|---|---|---|
| Owner | all | all | all | all | all | all |
| Manager | all | all | all | | | all |
| Member | own | own | | | | |
| Viewer | all | | | | | |

```rust
impl Date {
    /// The calendar day at `at` milliseconds, `offset` minutes east of UTC.
    pub fn on(at: i64, offset: i64) -> Self;
}
```

If #144 has already put this function in the core, it is reused and not added. Either way the number series calls it and keeps no arithmetic of its own.

## Operations

One area file, mounted at `/documents` with the key `documents`. **T** a read tool, **P** a proposal, **H** by hand only.

| Operation | Kind | Needs | Body | Answers | |
|---|---|---|---|---|---|
| `types` | list | read | nothing | records of kind `document_types`: `name`, `sort`, `retired_at` (null while in use) | T |
| `type-save` | write | documents | `key`, `name`, `sort` | the key | H |
| `type-retire` | write | documents | the type's key; documents already held keep it | the key | H |
| `type-restore` | write | documents | a retired type's key | the key | H |
| `required` | read | read, on the job | the job's id | a title, a tab and a type a line: the lines `require` takes | T |
| `require` | write | write, on the job | the job's id, then those lines; the job's whole set | the job's id | P |
| `upload` | create | documents | `worker_id`, `type`, `expires_on`, `name`, content | the new document's id | H |
| `replace` | create | documents | the replaced document's id, `expires_on`, `name`, content | the new document's id | H |
| `held` | read | read | the worker's id | `may_write` and the worker's current documents | T |
| `earlier` | list | read | `worker_id`, `type` | records of kind `earlier_documents`, newest first | T |
| `crew` | read | read, on the job | the job's id | `may_write`, the chips and the required rows | T |
| `file` | read | read | a document's id, current or earlier | the file's content, as sent | H |

Refusals: `upload` when the worker holds a document of that type ("replace it instead"); `replace` when the id names no document (not found) or one already replaced ("not the current document"); either with an unknown worker or type (not found), an expiry that is not a day, or an empty name. An upload with an expiry in the past is allowed and stands expired.

The content travels as the last part of the body and is stored through the host's files under a tag of its own per worker, exactly as a report photo is under its report's tag today. The core does not read it.

`/documents/crew` answers, for a job whose seat `s1` needs two types:

```json
{
  "may_write": 1,
  "seats": [{ "id": "s1", "worker_id": "w1", "valid": 0, "ext": {} }],
  "required": [
    { "id": "s1/first_aid", "seat_id": "s1", "type": "first_aid", "standing": "expired", "document_id": "d2", "ext": {} },
    { "id": "s1/permit", "seat_id": "s1", "type": "permit", "standing": "missing", "document_id": null, "ext": {} }
  ]
}
```

Required rows come in the type list's order. A seat with nobody in it is in neither list.

`/documents/held` answers:

```json
{
  "may_write": 1,
  "documents": [
    { "id": "d2", "worker_id": "w1", "type": "first_aid", "standing": "valid", "name": "card-2027.pdf", "size": 48211,
      "expires_on": "2029-03-10", "added_by": "p7", "added_at": 1804000000000, "earlier": 1, "ext": {} }
  ]
}
```

`/documents/earlier` answers:

```json
[
  { "id": "d1", "name": "card.pdf", "size": 40112, "expires_on": "2027-03-10", "added_by": "p3", "added_at": 1741000000000,
    "replaced_by": "p7", "replaced_at": 1804000000000, "ext": {} }
]
```

The popover is `crew`'s required rows for the seat, joined to `held` by document id, then every other document of `held` under "Other documents (N)". A person is an id in every answer; the client shows the name, as it does for an approval's decider.

Each write leaves its audit row and its event, `documents.upload`, `documents.replace`, `documents.require` or `documents.type-save`, like every write.

## Web types

One new module, `documents` in the web package. Its builders are pure: data in, Blocks out.

```ts
export type Held = { id: string; type: string; file: string; standing: "valid" | "expired"; added: string; expires?: string; earlier: number };

export type Needed = { type: string; held: Held | null };

export type SeatDocuments = { seat: string; worker: string; valid: boolean; needed: Needed[]; other: Held[]; write: boolean };

export type EarlierVersion = { id: string; file: string; added: string; expires?: string; replacedBy: string; replacedAt: string };

export const chip: (seat: SeatDocuments) => Block;
export const popover: (seat: SeatDocuments) => Block[];
export const earlier: (held: Held, versions: EarlierVersion[]) => Block[];
```

A missing type is `held: null`, so "missing with a file" cannot be written. `type`, `worker` and `replacedBy` are display names the host has already resolved. `write` is the server's `may_write`.

| Action | Values | Drawn when |
|---|---|---|
| `document-view` | the document's id | always, on a held or earlier document |
| `document-replace` | the document's id | `write`, on a required type that is held |
| `document-upload` | the seat's worker and the type | `write`, on a required type that is missing |

Other documents and Earlier versions draw View only.

## Module boundaries

| Module | Holds | May call | Must not |
|---|---|---|---|
| the core's `document` file | `Standing`, `Expiry` | `Date` | touch a store, a clock or a file |
| `crates/openworks-core/src/who.rs` | the sixth word and its row | | |
| the three query files | SQL constants | | hold a rule; update or delete a document row |
| the documents area | the ten operations | the core rule; its three query files; `today`; the job check of `crates/openworks/src/areas/jobs.rs`; the file store of `crates/openworks/src/areas/files.rs`; the body and record helpers the other areas share; the router's JSON sections | be called by another area |
| `crates/openworks/src/areas/orgs.rs` | `today(call, tx)`: the company's day at the call's time | the offset read #144 adds to the orgs queries, `Date::on` | |
| seats, board, today | unchanged | | read documents: the chip is its own read and blocks nothing |
| `crates/openworks/src/areas/files.rs` | unchanged | | answer a file's content: only the documents area's `file` does, for its own rows |
| the server crate | one new test file | | add a route: the mount is the route |
| the web `documents` module | the three builders and their types | Blocks' types, `web/src/shell.ts` | fetch, read the clock, decide a standing or a right |
| a pack | may hook `documents.*` events and extend `document_types` | the core only | |

The layers do not change: core, then db, then app, then server; the web takes data from its host.
