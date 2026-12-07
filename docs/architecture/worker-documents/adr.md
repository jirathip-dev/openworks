# ADR: worker documents are kept rows in a chain

## Summary

Decision: Three new tables: the company's document types, a worker's documents, and the types a job (or one of its seat titles) requires. A document row is never changed or deleted. A replacement is a new row that points at the one it replaces, so the history is that chain and every version keeps its own file. Valid, expired or missing is worked out on each read from the expiry day and the company's day; it is never stored, and it never blocks an assignment. Viewing needs the read right. Upload and Replace need a new right, "documents", held by Owner and Manager.
Slices: one PR, five commits, each green: (1) the core rule and the new right, (2) the migration and the queries, (3) the documents operations with their tests, (4) a Postgres test of the chain's constraints, (5) the chip, the popover and Earlier versions on the web, from the approved design. It is built after #144, which gives a company its time zone.
Open questions: three. (1) Is "documents" a right of its own, held by Owner and Manager until #133 hands rights out by team? My default is yes; the other choice is the plain write right, which every Member holds. (2) Found while reading: a stored file's content is also copied into the event log, where an assistant can read it back, and documents would inherit that. My default is its own issue, merged before this one ships. (3) Document types and a job's required types get operations here but no screen, because the AC's design list names only the popover and Earlier versions. My default is to leave it so.

## Question

openworks has workers, seats and stored files, but nothing that says a worker holds a certificate, a permit or a licence, when it runs out, or which of them a job's seats need. The issue fixes the outline: company-defined types, a file and an optional expiry, a replaces link instead of edits, a chip per seat with a popover. Five things are left to decide:

1. How the chain is stored, and what stops it forking or crossing workers.
2. Where a job's required types live, for the whole job and for one seat title.
3. Where "valid" is worked out, and what "today" is. openworks has no clock in the core and, until #144, no time zone.
4. Which right guards which operation.
5. How View opens a file. Today files go in and never come out: no operation answers a file's content.

## Options

**The chain**

1. **One row per version, each naming the row it replaces.** What the issue describes. Rows are only ever inserted. The current document is the row nothing replaces.
2. **A head row plus numbered version rows.** Two tables for one fact, and the head row is updated on every replace.
3. **The kept-versions engine of #134.** That engine snapshots a record that people edit and can roll it back. A document is never edited and its history has no restore, so it would use none of it.

**Where valid is decided**

1. **In the core, on each read.** One pure rule over the expiry day and the company's day. Nothing to keep in step, and the day turns over with no write.
2. **A stored status, flipped by due work.** Wrong between the expiry and the next run, and due work has nothing else to do here.
3. **In the web.** The browser's clock and time zone would decide, so two people could see two answers for one seat.

**The right for Upload and Replace**

1. **The write right.** No new right. Every Member holds it, so everyone who can assign crew could also replace a certificate, and "hidden without it" would only ever apply to a Viewer.
2. **A right of its own, "documents".** One more row in the role table today, and one more named right once #133 lands. Assigning crew and vouching for a person's papers become separate.
3. **Wait for #133 and declare it there.** No rework, but this issue then waits on a rewrite of permissions it does not otherwise need.

**Opening a file**

1. **A read in the documents area that answers one document's file.** It checks the caller, the company and that the file belongs to a document row.
2. **A general read in the files area, by file id.** It would also hand out report photos and signatures to anyone who can read, past the project scope their own areas apply.
3. **Leave it to the host.** The host has the files, but then the host, not the core, decides who may see them.

## Decision

Chain option 1, valid option 1, right option 2, file option 1. Shapes are in [`shapes.md`](shapes.md), states in [`statechart.md`](statechart.md).

1. **Document types** are the company's own list, like its stages and hour kinds: a key, a name and a sort. Saving one needs settings. A type is never deleted.
2. **A worker's documents** are rows of a worker, a type, a stored file, an optional expiry day, who added it and when, and optionally the row it replaces. No operation updates or deletes one. The database holds the chain's shape: a worker has one first document per type, a row is replaced at most once, and a replacement belongs to the same worker and type as the row it replaces. So a worker has exactly one current document per type, and every other row of that worker and type is an earlier version.
3. **Upload and Replace are two operations over one insert.** Upload is the first document of a type for a worker and is refused when one exists. Replace takes the current document's id and nothing that could move it to another worker or type; it is refused for a row that is already replaced. Each stores a new file. Both are by hand only, never an assistant's proposal.
4. **Who replaced it and when** is read from the replacing row: its author and its time. Nothing is written to the old row.
5. **A job's required types** are rows of a job, a seat title and a type. An empty title means every seat of the job; a title means the seats with that title. A seat needs both sets. Saving them replaces the job's whole set and needs the write right on that job, like its seats.
6. **Standing** is `valid`, `expired` or `missing`, per worker and type, worked out by the core on each read. A document with no expiry is valid. One with an expiry is expired from that day on. The day is the company's: the time of the read shifted by the company's UTC offset from #144.
7. **A seat's chip** is valid when every type the seat needs stands valid for the person in it, and not valid otherwise. A seat nobody sits in has no chip. A seat that needs nothing is valid.
8. **The chip informs and never blocks.** Assigning a person with an expired or missing document is allowed, and the board's readiness does not count it. Blocking would be a new rule the issue does not ask for.
9. **Rights.** Read: the lists, the standing, Earlier versions and the file. Documents: Upload and Replace. Write on the job: its required types. Settings: the type list. The two reads the web draws from also answer whether the caller may write, so the server decides what is hidden.
10. **"Documents" is a sixth word** in today's role table, granted to Owner and Manager across the company. Under #133 it becomes a named right a team or a person is given, with no change to the operations.
11. **View** is one read that answers the file of the document with the given id, exactly as it was sent. It works for earlier versions too. It is by hand only: a file is never in an assistant's answer.

## Consequences

- History cannot be lost by a bug in an operation: there is no update or delete query for the table to misuse, and the database refuses a fork.
- A document uploaded to the wrong person cannot be removed, only replaced. Removing or withdrawing one would be a new issue.
- One current document per worker and type. A person with two papers of the same kind needs two types.
- Standing is as of today, not as of the days the seat works. A certificate that runs out before the job starts shows valid until its day; the popover shows the date.
- A company's day follows a fixed UTC offset, as #144 decides. A company that changes its clocks twice a year changes its offset in setup.
- The calendar arithmetic that turns a time into a day exists once, in the core. The number series' copy is deleted in the same commit, because the duplication gate allows none.
- `Word::ALL` grows to six, which changes a public item. No release is tagged yet; once one is, this is a breaking release for the surface gate.
- The role table test names the five words, so it cannot stay as it is. It moves from the frozen `crates/openworks/tests/router.rs` to a test file of its own, as the hot-files ADR says a router test that must change does. Removed lines pass the frozen rule.
- The standing, the dates and the file names are in read tools an assistant may call. The file itself is not.
- The new tables join the company export through the export list in `crates/openworks-db/src/schema.rs`, and their files are in it already as stored files.
- Until the event log stops copying file content (open question 2), an uploaded document's content is also in its event, as a report photo's is today.
- Nothing in the default screens sets the type list or a job's required types (open question 3). Until a screen does, a host sets them through the operations, and a job that requires nothing shows every chip valid.

## `.drover/arch.toml`

No lines. This issue converts no hot file and adds no list: its code is new files in folders that are already collected, and its three edits to shared Rust files are a few lines each. `web/src/index.ts` and `web/src/mount.ts` are hot and belong to #166; the web slice adds one export line and follows whatever layout #166 has landed by then.
