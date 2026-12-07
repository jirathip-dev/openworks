# Shapes: the manpower request

The tables, the types, the statechart, the routes, the module boundaries and the web shapes. Why: [`adr.md`](adr.md). Rust, SQL and TypeScript here are sketches of the shape, not the final spelling.

## Tables

One migration, `migrations/NNNN_manpower_requests.sql`, numbered to sort after `0015_seats.sql`.

```sql
create table if not exists works.manpower_requests (
    org_id text not null references works.orgs (org_id),
    request_id text not null,
    job_id text not null,
    status text not null check (status in ('draft', 'submitted', 'approved', 'declined', 'withdrawn')),
    note text not null,
    asked_by text not null,
    asked_at bigint not null,
    primary key (org_id, request_id),
    foreign key (org_id, job_id) references works.jobs (org_id, job_id)
);

create table if not exists works.manpower_request_days (
    org_id text not null,
    request_id text not null,
    day text not null,
    primary key (org_id, request_id, day),
    foreign key (org_id, request_id) references works.manpower_requests (org_id, request_id)
);

create table if not exists works.manpower_request_lines (
    org_id text not null,
    line_id text not null,
    request_id text not null,
    sort bigint not null check (sort > 0),
    title text not null check (title <> ''),
    heads bigint not null check (heads between 1 and 99),
    hours bigint not null check (hours between 1 and 2400),
    worker_id text,
    primary key (org_id, line_id),
    unique (org_id, request_id, sort),
    check (worker_id is null or heads = 1),
    foreign key (org_id, request_id) references works.manpower_requests (org_id, request_id),
    foreign key (org_id, worker_id) references works.workers (org_id, worker_id)
);

create table if not exists works.manpower_request_seats (
    org_id text not null,
    seat_id text not null,
    line_id text not null,
    primary key (org_id, seat_id),
    foreign key (org_id, seat_id) references works.seats (org_id, seat_id),
    foreign key (org_id, line_id) references works.manpower_request_lines (org_id, line_id)
)
```

`asked_by` and `asked_at` are who saved it last and when. `hours` is hundredths of an hour, as in `report_hours`. No column holds money and no name is a trade's. `works.seats`, `works.seat_days` and `works.approvals` do not change.

## Core types

`crates/openworks-core/src/manpower.rs`, pure, in the pattern of `report.rs`:

```rust
pub enum RequestStatus { Draft, Submitted, Approved, Declined, Withdrawn }

pub enum RequestStep { Edit, Submit, Approve, Decline, Withdraw }

impl RequestStatus {
    /// Where a step takes a request in this status, as the statechart draws it; `None` refuses the step.
    pub const fn after(self, step: RequestStep) -> Option<Self> {
        match (self, step) {
            (Self::Draft, RequestStep::Edit) => Some(Self::Draft),
            (Self::Draft, RequestStep::Submit) | (Self::Submitted | Self::Declined, RequestStep::Edit) => Some(Self::Submitted),
            (Self::Submitted, RequestStep::Approve) => Some(Self::Approved),
            (Self::Submitted, RequestStep::Decline) => Some(Self::Declined),
            (Self::Submitted, RequestStep::Withdraw) => Some(Self::Withdrawn),
            _ => None,
        }
    }

    /// Whether a request in this status may be discarded, which deletes it.
    pub const fn discards(self) -> bool { matches!(self, Self::Draft) }
}

/// Who a line asks for: a number of open seats, at least one, or one named worker.
pub enum Asked { Anyone(u8), Worker(Id) }

impl Asked {
    /// The worker of each seat the line becomes: none for each open head, or the one named.
    pub fn seats(&self) -> Vec<Option<&Id>> { … }
}
```

`Asked` is built only by the area's line parser, so a named line with three heads cannot exist in Rust either.

## Statechart

```mermaid
stateDiagram-v2
    [*] --> draft: save
    draft --> draft: save
    draft --> [*]: discard (by hand)
    draft --> submitted: submit (asks the approval)
    submitted --> submitted: save (its approval is closed and asked again)
    submitted --> approved: its approval is decided yes (the seats are made)
    submitted --> declined: its approval is decided no (note)
    submitted --> withdrawn: withdraw (its approval is closed)
    declined --> submitted: save (asked again)
    approved --> [*]
    withdrawn --> [*]
```

A test holds this: every state and move here, and no other.

The request and its approval row move in one transaction and always read as one of these pairs:

| Request | Its approval of kind `manpower_request` | Seats from it |
|---|---|---|
| draft | none | none |
| submitted | one pending | none |
| approved | approved | one per head, linked |
| declined | rejected | none |
| withdrawn | none live (the pending one closed, stored as `reset`) | none |

## Routes

Mount `/manpower`, key `manpower`, every operation `Reach::Org`. The word is checked on the job's project, as for seats.

| Route | Declared | Needs | Body | Answers |
|---|---|---|---|---|
| `list` | list, record `manpower_requests` | Read | the job's id | its requests, newest first: job, status, note, asked by, asked at, days, heads |
| `get` | list, record `manpower_requests` | Read | the request's id | that one record |
| `lines` | list, record `manpower_request_lines` | Read | the request's id | its lines in order: title, heads, hours, worker, seats; each with `ext` |
| `save` | create | Write | the id (empty adds), the job, the days, the note, then a line each of id (empty adds), title, heads, hours, worker | the request's id |
| `submit` | write | Write | the id | the approval's id |
| `withdraw` | write | Write | the id | the request's id |
| `discard` | write, by hand | Write | the id | the request's id |
| `/approvals/decide` (exists) | write | the kind's right | the approval's id, yes or no, then a note | as today |

Refusals, each a 400 naming the request or line:

- `save`: a job that is finished or cancelled; no day, more than 31, or a text that is no day; no line; an empty title; heads or hours out of range; a named line with heads other than one; a worker unknown, inactive or named twice; a request that is approved or withdrawn.
- `submit`, `withdraw`, `discard`: a status the statechart gives no such move.
- `/approvals/decide` yes: a finished or cancelled job; a named worker who already holds a seat of the job on one of the days. The whole decision rolls back.
- `/approvals/request` and `/approvals/reset`: the kind `manpower_request`.

## Module boundaries

New files, each in a collected folder:

| File | Holds |
|---|---|
| `migrations/NNNN_manpower_requests.sql` | the four tables |
| `crates/openworks-db/src/queries/manpower.rs` | their SQL |
| `crates/openworks-core/src/manpower.rs` | `RequestStatus`, `RequestStep`, `Asked` |
| `crates/openworks/src/areas/manpower.rs` | the seven operations, `mount()`, `KIND`, `decided` |
| `crates/openworks/tests/manpower.rs` | the area's tests |
| `crates/openworks-server/tests/manpower.rs` | the SQL against Postgres |
| `web/src/request.ts` | the phone screen |

Edited files: `areas/approvals.rs` (the kind in its list, `ask`, `close`, the call to `decided`, the two refusals, `decide`'s query list), `areas/seats.rs` (`add` taken out of `save`), `queries/approvals.rs` (one query that closes a pending row; `OPEN` also reads the subject), `packs/example/src/lib.rs` (an extension on a line), and in the web `approvals.ts`, `shell.ts`, `mount.ts`, `index.ts`.

Who may call whom:

```
areas/manpower  ──▶  approvals::ask, approvals::close        to ask, ask again and withdraw
areas/manpower  ──▶  seats::add                              the only way it writes a seat
areas/manpower  ──▶  jobs::job, openworks_db::manpower       its own rows
areas/approvals ──▶  manpower::KIND, manpower::decided       after it writes a decision of that kind
areas/seats, areas/board, areas/today, areas/plans            call nothing of manpower
openworks-core::manpower                                      calls nothing
a pack          ──▶  openworks-core only                     an Extension on `manpower_request_lines`, its own route
```

```rust
/// Asks the kind's approval on a subject, closing a pending one first; answers the new approval's id.
pub(crate) fn ask(call: &Call, tx: &mut dyn Tx, kind: &Approval, subject: &str, note: &str) -> Result<String, Fail>

/// Closes the pending approval of the kind on a subject, if there is one.
pub(crate) fn close(call: &Call, tx: &mut dyn Tx, kind: &Approval, subject: &str) -> Result<(), Fail>

/// Adds a seat to a job with its title, worker and days under the seat rule; answers its id.
pub(crate) fn add(call: &Call, tx: &mut dyn Tx, job_id: &str, title: &str, worker: Option<&Id>, days: &BTreeSet<String>) -> Result<String, Fail>

/// The request's approval kind; its right is the one constant #143 changes.
pub(crate) const KIND: Approval = Approval { key: "manpower_request", needs: Word::Approve, signature: false };
```

Never: `areas/manpower` running `seats::ADD` itself; a second route that decides a request; the core or the database crate naming a pack.

## Web shapes

```ts
export type RequestStatus = "draft" | "submitted" | "approved" | "declined" | "withdrawn";

export type Line = { id: string; position: string; heads: number; hours: number; worker?: { id: string; name: string }; seats: number };

export type Request = {
  id: string | null;
  job: { id: string; title: string };
  days: Day[];
  note: string;
  status: RequestStatus;
  askedBy: string;
  declined?: string;
  lines: Line[];
  positions: string[];
  people: Person[];
};

export const request = (load: (id: string | null) => Request | Promise<Request>): Screen;
```

- `positions` are the titles workers and seats already carry, from the reads that exist; there is no positions table.
- The screen's actions are `save`, `send` (save, then submit), `withdraw` and `discard`; the host's `act` maps them to the routes, as for the other screens.
- `SlotName` gains `"pack-request"`. `Destination` gains `requests`, opened as `/requests/new?job=<id>` and `/requests/<id>`; whether it gets a rail link is the design's call.
- In `approvals.ts`, `Waiting.kind` gains `"request"`. Its card carries the job, days, note and one fact row per line; Approve and Decline call `/approvals/decide`.
