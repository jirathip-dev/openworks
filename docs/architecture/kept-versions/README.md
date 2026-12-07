# Kept versions for daily reports and jobs

## Summary

Decision: Every save of a daily report or a job adds one row to one new table: its number, who, when, the operation, and the record's full values right after it. The values before any save are the version before it; an older record's first kept save also keeps the values it found. Diff compares two versions field by field. Rollback is an ordinary edit that writes an old version's entered values back as the next version; it never moves a status. Each edit names the version it read and is refused once the record has moved on.
Slices: one PR, six commits, each green: (1) core: the field document, the diff, the stale refusal; (2) database: the versions table and a version on jobs; (3) the keeper every write of the two records goes through; (4) reports: history, diff, rollback; (5) jobs: the same; (6) packs: a hook is handed each kept version, a rollback's like any save's.
Open questions: two. (a) The two-people guard the issue calls existing is not in the code: reports only count versions, no save checks one, and jobs have none. I build it here and make it required on every edit of the two records. Default: yes. (b) The AC names no screen, so this ships the routes only and the History panel goes to a design-first issue. Default: yes.

## Files here

- [`adr.md`](adr.md): the question, what the code does today, the options, the decision, its consequences, how another record adopts it.
- [`shapes.md`](shapes.md): the table, the field document, each record's fields, the types, the keeper, the operations, which module may call which.

## How the code reads afterwards

### A person at the API

Bodies stay lines, as everywhere in openworks. An edit's first line is now the id, a tab, and the version the caller read.

```text
POST /daily-reports/versions     r1
  [{"id":"1","number":1,"by":"ann","at":1700000000000,"operation":"daily_reports.save","restores":null,"ext":{}},
   {"id":"2","number":2,"by":"ann","at":1700000060000,"operation":"daily_reports.set-hours","restores":null,"ext":{}},
   {"id":"3","number":3,"by":"bo","at":1700000120000,"operation":"daily_reports.set-hours","restores":null,"ext":{}}]

POST /daily-reports/diff         r1 / 2 / 3            (one line each: id, from, to)
  [{"id":"hours/ada/t1/regular","old":"800","new":"750","step":0,"ext":{}},
   {"id":"hours/bo/t2/regular","old":null,"new":"400","step":0,"ext":{}}]

POST /daily-reports/rollback     r1<tab>3 / 2          (id and the version read, then the version to restore)
  r1                                                   (now version 4, restores 2; versions 2 and 3 stay listed)

POST /daily-reports/set-hours    r1<tab>3 / ...        (someone still holding version 3)
  409 changed since it was read: report r1 is at version 4
```

An empty `from` compares with nothing, so `diff` then answers a version's full values. Jobs read the same under `/jobs`.

### An edit

The keeper wraps the write. What the operation checks about the record's state, it checks inside, where no one else can change the record any more. (`checked` stands for today's line checks.)

```rust
fn set_hours(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let (line, body) = call.body.split_once('\n').unwrap_or((call.body, ""));
    let (id, read) = versions::read(line)?;
    KEPT.keep(call, tx, id, Basis::Edit(read), &mut |tx| {
        let job_id = editable(call.who, tx, id)?;
        let rows = checked(call.who, tx, &job_id, body)?;
        tx.run(CLEAR_HOURS, &[org(call.who), text(id)])?;
        rows.iter().try_for_each(|row| tx.run(ADD_HOURS, row).map(drop))
    })?;
    Ok(id.to_owned())
}
```

### A step, an add, a create

A status move names no version: its own from-status holds it. It is kept all the same, so history shows who approved or cancelled.

```rust
KEPT.keep(call, tx, id, Basis::Step, &mut |tx| changed(tx.run(MOVE, &params)?).map(drop))?;
```

`photo-add` is a `Basis::Step` too (it adds, it replaces nothing). Starting a report is `Basis::New`: version 1, with who started it.

### Rollback

One operation per record, declared like its other writes, so the record's write right and reach apply.

```rust
/// Puts back what was entered at an earlier version, from an `id` and version-read line, then the version to restore; answers its id.
pub const ROLLBACK: Declaration =
    openworks_core::write!("rollback", needs: Write, queries: [GET, jobs::GET, versions::GET, CLEAR_HOURS, ADD_HOURS, ...], rollback);

fn rollback(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [line, to] = lines(call.body)?;
    let (id, read) = versions::read(line)?;
    report(call.who, tx, id, Word::Write)?;
    KEPT.rollback(call, tx, id, read, number(to)?)
}
```

`KEPT.rollback` reads version `to`, drops the fields only a step moves, and calls the record's own `restore` inside `keep`. For a report, `restore` starts with `editable`, so an approved report refuses a rollback as it refuses any edit.

### A pack

A hook has no transaction, so the keeper hands it the values. A rollback arrives exactly like a save: `fields` is what the record holds now, `prior` what it held before.

```rust
impl Hook for Tally {
    fn before_commit(&self, change: &Change) -> Result<(), Fail> {
        for version in change.kept.iter().filter(|version| version.record == "daily_reports") {
            let changed = openworks_core::diff(&version.prior, &version.fields);
            self.recount(&version.id, &changed)?;
        }
        Ok(())
    }
}
```

A pack reads older versions as the example pack reads events: its own declared query over `works.record_versions`, in its own extension or route. The table in [`shapes.md`](shapes.md) is that contract.

### Another record, later

Say tasks. Its own files only: a `version` column if it has none; a bump and a snapshot query; one new area file with its `Kept`, its `restore` and the three operations; each of its writes wrapped in `keep`. The steps are in [`adr.md`](adr.md).

## Statecharts

### One kept write

```mermaid
stateDiagram-v2
    [*] --> held: bump the record's version (this takes its row, so a second write of the same record waits here)
    held --> refused: an edit named a version that is not the one before the bump (409)
    held --> baselined: no version kept yet, so the values found are kept as they are, with no who or when
    held --> written: the operation's own checks and statements
    baselined --> written: the operation's own checks and statements
    written --> refused: a rule or a constraint refuses
    written --> kept: the values now, with who, when and the operation, under the new number
    kept --> refused: a pack's before_commit refuses
    kept --> [*]: commit, then after_commit
    refused --> [*]: the whole transaction rolls back, bump and version included
```

### A record's versions

```mermaid
stateDiagram-v2
    direction LR
    v1 --> v2: edit by ann
    v2 --> v3: edit by bo
    v3 --> v4: rollback to v1 by ann
```

Version 4 holds what was entered at version 1. Versions 2 and 3 stay listed and can be restored in turn. A number is never reused and no row is ever changed or removed, except with a discarded draft (see the ADR).

### The records' own charts

Neither chart in [`../core/statecharts.md`](../core/statecharts.md) gains a state or a transition.

- Daily report: a rollback is the `edit` transition. Draft and submitted take it; approved and voided refuse it.
- Job: a rollback is a save. Where it would change the planned window it is also a `reschedule`, and where it would change the actual start it is also `record actual dates`, each refused where the chart refuses that step.
