# ADR: kept versions for daily reports and jobs

## Summary

Decision: Every save of a daily report or a job adds one row to one new table: its number, who, when, the operation, and the record's full values right after it. The values before any save are the version before it; an older record's first kept save also keeps the values it found. Diff compares two versions field by field. Rollback is an ordinary edit that writes an old version's entered values back as the next version; it never moves a status. Each edit names the version it read and is refused once the record has moved on.
Slices: one PR, six commits, each green: (1) core: the field document, the diff, the stale refusal; (2) database: the versions table and a version on jobs; (3) the keeper every write of the two records goes through; (4) reports: history, diff, rollback; (5) jobs: the same; (6) packs: a hook is handed each kept version, a rollback's like any save's.
Open questions: two. (a) The two-people guard the issue calls existing is not in the code: reports only count versions, no save checks one, and jobs have none. I build it here and make it required on every edit of the two records. Default: yes. (b) The AC names no screen, so this ships the routes only and the History panel goes to a design-first issue. Default: yes.

## Question

How does openworks keep every save of a daily report and of a job, so that a person can list them, see what changed between any two and roll back to one, with nothing lost; how does a stale save get refused; how does a pack see all of it; and how does a third record join later without a rewrite?

## What the code does today

Read at `5ed9170`, which contains the issue's `fb703cb`.

- `works.daily_reports.version` starts at 1, and `EDIT` and `MOVE` in `crates/openworks-db/src/queries/reports.rs` add one. No operation takes a version from its caller, so nothing refuses a stale save. Two people who set a report's hours one after the other both succeed, and the first one's lines are gone.
- `works.jobs` has no version column at all (`migrations/0008_jobs.sql`).
- The trail is `works.audit` (who, operation, when) and `works.events` (operation and the request body). Neither holds a record's values.
- `works.plan_versions` already keeps a job's plan as one text document each time the plan is replaced. That is the house precedent: a snapshot as text, restored by writing it back.
- A hook gets `Change { org, person, operation, body, at }` and no transaction (`crates/openworks-core/src/pack.rs`), so a pack cannot read anything while it decides.
- A report is edited through four section writes (`set-hours`, `set-progress`, `set-weather`, `set-issues`) plus `photo-add`; a job through `save` and `reschedule`. Statuses move through their own operations, and a project's stage move opens or un-wins its jobs.

## Options

**Where the values are kept**

| | Option | Why or why not |
|---|---|---|
| A | One table, one row per save, the whole record as a field document, written right after the save | Chosen. One generic diff, one generic rollback, one row to read per version, nothing to replay. |
| B | The same, written before the save (the prior values on the row, as `plan_versions` does) | Needs no baseline, but who made a version and what it held sit on two different rows, and the current version is a special case in every read. |
| C | A history table beside each of the seven tables | Typed columns, but every later column is added twice, and diff and rollback are written again per record. |
| D | Field deltas only | Small rows, but a version's values need a replay from the first one, and one bad row spoils all after it. |
| E | Rebuild from `works.events` | Not possible: an event holds what was sent, not what the record held. |

**How a save says what it read**

| | Option | Why or why not |
|---|---|---|
| 1 | In the body: the id line carries the version, and it is required | Chosen. The body is the one thing every way in already carries: HTTP, an assistant's proposal confirmed minutes later, the server's inbox, a host's call. |
| 2 | An `If-Match` header | Lost wherever a write is stored and replayed, which keeps the path and the body only. |
| 3 | Optional | A guard that is skipped by leaving a field out guards nothing, and it would be a second way to save. |

**Where the routes live**: under each record (`/daily-reports/rollback`, `/jobs/rollback`), not one shared `/versions`. The record's own right and reach apply with no new rule, the event is named for the record, and a shared route would have to declare every kept record's queries in one list that each adopting record edits.

## Decision

1. **One table, `works.record_versions`.** A row per save: the record kind and id, the number, who, when, the operation, the number a rollback restored, and the fields. The record's `version` column is the number of its latest row. Rows are only ever added.
2. **A version is the record's full values after a save**, as one text document of `field<tab>value` lines. A field is named by the record's own keys, such as `hours/<worker>/<task>/<kind>` or `photos/<attachment>`; a field that is not there is null. Photos are kept as references: no operation deletes an attachment or its file, so an old version's photos always resolve.
3. **Prior values are the version before.** A record with no version yet (every report and job that exists when this ships, and every job, since a job is created by its project or an import, not by a save) gets a baseline at its first kept save: the values found, under the number it had, with no who or when. Starting a report writes version 1 itself, with who started it.
4. **Diff is generic and pure**: two documents in, one line out per field whose value differs, with old and new. It lives in the core crate and knows no record.
5. **Rollback is an edit.** It reads the chosen version, leaves out the fields only a step moves (a status, a job's number and finish), and writes the rest back through the record's own `restore` under the record's own rules. The result is the next version, marked with the number it restored. Statuses keep moving only by their steps, so no statechart is bypassed and #136's uncancel stays a step.
6. **The stale check is the bump.** Every kept write first adds one to the record's version, which takes the record's row until commit. An edit or a rollback names the version it read; if that is not the version before the bump, it is refused with a new `Fail::Stale` (409) and everything rolls back. A step or an add names no version; it waits for the row like any other write and then checks the record as it now is.
7. **One keeper, no way around it.** `Kept::keep` is the only code that bumps a version and the only code that writes a version row. A test walks every mounted operation and fails one whose queries change a kept table without declaring the keeper's.
8. **Packs.** `Change` gains `kept`: for each record the write kept, its kind, id, number, prior fields and fields. A rollback is declared, trailed and hooked like any write, and its `kept` entry has the same shape as a save's. Older versions are read with the pack's own declared query over the table.

## Consequences

- The id line of six operations changes to `<id><tab><version>`: a report's four `set-*`, and a job's `save` and `reschedule`. About 45 calls in `crates/openworks/tests/reports.rs` and 7 in `crates/openworks/tests/projects.rs` change with it, mechanically, in their own commit. Both files are on the hotspots list, so every new test goes in a new test file.
- Jobs gain `version` in every read, so each job answer gains one field.
- Public surface: `Fail::Stale`, `Change.kept`, two fields on `Call` (the operation's name, and where the keeper hands its versions), and the new core types. The example pack compiles unchanged.
- Each save costs four more statements (bump, latest version, snapshot, insert) and one row holding the whole record, about 2 kB for a report with fifty lines of hours. Nothing prunes versions; an export carries them.
- History starts when this ships. Edits made before it cannot be listed; the baseline is the oldest version a record has, and a report's numbers may start above 1.
- Two people editing different parts of one report still collide, because the version is the report's. The second gets the 409 and reads again. #135's single Save makes that the natural unit.
- An approved or voided report refuses a rollback until it is reopened or restored, like any edit.
- `discard` deletes a draft, so it deletes that draft's versions too. #135 replaces discard with a soft delete, which is a step and is kept.
- `works.plan_versions` stays as it is. Folding a job's plan into kept versions is possible later and is not asked for here.
- `crates/openworks/src/areas/reports.rs` is at 584 of its 600 lines. The version operations go in their own area file; if wrapping its writes still pushes it over, `print` and its template renderer move to an area file of their own.

## How another record adopts it

All in the record's own files; no shared file is edited but one line of the enforcing test.

1. A migration adds `version bigint not null default 1` if the table has none.
2. Its queries file gains `BUMP` and `SNAPSHOT`.
3. A new area file holds its `Kept` (kind, the two queries, its step-only fields, its `restore`) and the three operations `versions`, `diff`, `rollback`, mounted under the record's prefix.
4. Each of its writes is wrapped in `keep`; each edit's id line takes the version.
5. Its tables are added to the enforcing test.

A pack's own record cannot adopt it yet: the keeper is in the app crate, which a pack may not use. Moving it under the core's `Tx` is the step to take when a pack asks.

## How this meets the AC

- "Saving N times leaves N versions, each with who, when and prior values": each save adds exactly one row with who and when; its prior values are the row before, which the baseline guarantees is there. The test saves N times, lists, and reads each version's prior with `diff`.
- "Diff names each changed field with old and new value": the `diff` read, any two numbers of one record.
- "Rollback restores the chosen values as a new version; the version between is still listed": decision 5.
- "The guard still refuses a stale save": decision 6; a test on the memory host for the refusal, and one on Postgres with two connections for the wait.
- "Read with the record's read right; rollback needs its write right": each operation is declared with that word and runs the record's own reach check first.

## `.drover/arch.toml`

No lines to add. No hot file is converted, and every new file lands in a folder that is already collected: `migrations`, `crates/openworks-core/src`, `crates/openworks-db/src/queries`, `crates/openworks/src/areas`, `crates/openworks/tests`. The keeper sits beside `crates/openworks/src/router/series.rs`, which no list collects.
