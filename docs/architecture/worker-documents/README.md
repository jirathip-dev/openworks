# Worker documents with version history

## Summary

Decision: Three new tables: the company's document types, a worker's documents, and the types a job (or one of its seat titles) requires. A document row is never changed or deleted. A replacement is a new row that points at the one it replaces, so the history is that chain and every version keeps its own file. Valid, expired or missing is worked out on each read from the expiry day and the company's day; it is never stored, and it never blocks an assignment. Viewing needs the read right. Upload and Replace need a new right, "documents", held by Owner and Manager.
Slices: one PR, five commits, each green: (1) the core rule and the new right, (2) the migration and the queries, (3) the documents operations with their tests, (4) a Postgres test of the chain's constraints, (5) the chip, the popover and Earlier versions on the web, from the approved design. It is built after #144, which gives a company its time zone.
Open questions: three. (1) Is "documents" a right of its own, held by Owner and Manager until #133 hands rights out by team? My default is yes; the other choice is the plain write right, which every Member holds. (2) Found while reading: a stored file's content is also copied into the event log, where an assistant can read it back, and documents would inherit that. My default is its own issue, merged before this one ships. (3) Document types and a job's required types get operations here but no screen, because the AC's design list names only the popover and Earlier versions. My default is to leave it so.

## Files here

- [`adr.md`](adr.md): the question, the options, the decision, its consequences.
- [`shapes.md`](shapes.md): the tables, the core types, the operations and their answers, the web types, which module may call which.
- [`statechart.md`](statechart.md): a worker's standing on a type, a kept row, a seat's chip.

## How the code reads afterwards

A host, a test or the web client calls twelve operations under `/documents`. Bodies are lines, as everywhere in openworks.

| Call | Body | Needs | Answers |
|---|---|---|---|
| `/documents/type-save` | `first_aid`, `First aid`, `1` | documents | the key |
| `/documents/type-retire`, `/documents/type-restore` | `first_aid` | documents | the key |
| `/documents/require` | `j1`, then a title, a tab and a type a line (an empty title is every seat) | write, on the job | the job's id |
| `/documents/upload` | `w1`, `first_aid`, `2027-03-10`, `card.pdf`, the content | documents | `d1` |
| `/documents/replace` | `d1`, `2029-03-10`, `card-2027.pdf`, the content | documents | `d2` |
| `/documents/crew` | `j1` | read, on the job | each seat's chip and its required types |
| `/documents/held` | `w1` | read | the worker's current documents |
| `/documents/earlier` | `w1`, `first_aid` | read | `d1`, with who replaced it and when |
| `/documents/file` | `d1` | read | the old file, as it was sent |

`/documents/types` and `/documents/required` read the two lists back.

The area file declares them like any area. Replace takes only the old document's id, so it cannot change the worker or the type:

```rust
/// Stores a new version of the document with the body's id from `id`, `expires_on` (empty for none), `name` and content lines; answers the new document's id.
pub const REPLACE: Declaration = openworks_core::create!(
    "replace",
    needs: Documents,
    queries: [CURRENT, attachments::ADD, ADD],
    replace,
)
.by_hand();

fn replace(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let (id, expires_on, name, content) = sent(call.body)?;
    let old = current(call.who, tx, id)?;
    let file = File { name, content };
    add(call, tx, Version { worker: &old.worker, type_key: &old.type_key, replaces: Some(id), expires_on, file })
}
```

The read behind the chips asks the core for each standing, on the company's day:

```rust
fn crew(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let today = crate::orgs::today(call, tx)?;
    let seats = seated(call.who, tx, call.body.trim())?;
    let rows: Vec<Needed> = seats.iter().flat_map(|seat| needed(seat, today)).collect();
    Ok(json::sections([
        ("may_write", flag(call.who.role.grants(Word::Documents).is_some())),
        ("seats", json::page(&chips(&seats, &rows), &[])),
        ("required", json::page(&records(&rows), &[])),
    ]))
}
```

```rust
let standing = Standing::of(held.map(|document| document.expiry), today);
let valid = Standing::all_valid(&standings);
```

On the web, the screen that lists a job's seats places a chip per seated person and opens the popover from it. The builders take data and return Blocks; they fetch nothing:

```ts
const seat: SeatDocuments = { seat: "s1", worker: "Ana Silva", valid: false, needed, other, write: true };

chip(seat);                 // "valid" or "not valid"; both open the popover
popover(seat);              // the required types first, then "Other documents (2)"
earlier(held, versions);    // "Earlier versions (1)": dates, who replaced it and when, View
```

The host answers three actions: `document-view` (a document's id), `document-replace` (a document's id) and `document-upload` (a worker and a type). With `write: false` the builders emit only `document-view`.

## Layout

Every file is new unless marked. No frozen file gains a line.

```
migrations/<next>_worker_documents.sql                 the three tables
crates/openworks-core/src/document.rs                   Standing, Expiry
crates/openworks-core/src/who.rs                        edited: Word::Documents and its row of the role table
crates/openworks-core/src/job.rs                        edited: the company's day from a time and an offset
crates/openworks-db/src/queries/document_types.rs       LIST, GET, SAVE
crates/openworks-db/src/queries/worker_documents.rs     ADD, CURRENT, HELD, OF_JOB, EARLIER
crates/openworks-db/src/queries/required_documents.rs   LIST, CLEAR, ADD
crates/openworks-db/src/schema.rs                       edited: three lines of the export list
crates/openworks/src/areas/documents.rs                 the ten operations and their mount
crates/openworks/src/areas/orgs.rs                      edited: today(call, tx)
crates/openworks/tests/documents.rs                     the area's tests
crates/openworks/tests/roles.rs                         the role table test, moved out of the frozen router tests
crates/openworks-server/tests/documents.rs              the chain's constraints against Postgres
web/src/documents.ts                                    chip, popover, earlier and their types
web/test/documents.test.ts                              the builders against the approved design
```

## Slices

One PR. Each commit builds and passes the suite.

1. **Core.** `Standing` and `Expiry`; the company's day from a time and a UTC offset, with the number series' own copy of that calendar arithmetic deleted in its favour; `Word::Documents` with Owner and Manager in the role table; the role table test moves to its own test file.
2. **Database.** The migration, the three query files and the three export lines.
3. **Operations.** The documents area and its tests, which carry the AC: Replace links the new row to the old and Earlier versions shows it with who and when; View answers the old file; a Member is refused Upload and Replace and reads `may_write` as 0; a document expiring on 10 March makes its seat not valid from 00:00 on 10 March in a company at +07:00, and not a minute before.
4. **Postgres.** A second first document of one worker and type, a second replacement of one row and a replacement naming another worker's row are each refused by the database.
5. **Web.** The builders and their tests, from the design the owner approves: both chips open the popover, the required types come first, then Other documents (N), and without the right only View is drawn.

## Build order

- **After #144.** It adds a company's UTC offset. This issue reads it and adds no time zone of its own.
- **Either side of #133.** If #133 has merged when the build starts, "documents" is declared as a core right its way and no `Word` is added. If not, #133 carries the sixth word over with the other five.
- **The design stage** fixes how the chip, the popover and Earlier versions look and which Blocks draw them. This folder fixes only the data the builders take and the actions they emit.

## What was checked

Read, not run: the router writes a write's whole body to its event (`crates/openworks/src/router.rs`, `call` and `trail`), `/projects/changes` reads event bodies back and is offered to an assistant as a read tool, and no operation today answers a stored file's content. arch-check's frozen rule passes removed and edited lines and fails a hunk that grows, so the role table test leaves `crates/openworks/tests/router.rs` instead of growing there.
