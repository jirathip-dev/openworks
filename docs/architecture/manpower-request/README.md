# Manpower request: asked on the phone, approved into seats

## Summary

Decision: A manpower request is its own record: a job, its days, and lines of position, head count and hours, each open to anyone or naming one worker. It has five states and is decided in the one approvals inbox. A yes makes the seats in the same step: one new seat per head on the request's days, open unless the line names a worker, each seat remembering its line. Before a yes, and after a no or a withdraw, the plan is untouched. Hours stay on the request line. An approved request is final.
Slices: one PR, four commits, each green: (1) the tables, queries and the state rule; (2) the request's routes with edit-reopens, withdraw and a pack's line fields; (3) approval into seats through the planner's own seat rule; (4) the phone screen and the approval card, once the design is approved.
Open questions: two. (1) #133 and #143 say the core has no approval kind of its own and list manpower as a pack's right; this issue makes the request the core's one kind with a core right "approve manpower", so its build waits for #143. My default is yes to both. (2) An approved request cannot be edited: a change is a new request, or the planner edits the seats. My default is yes; the other way needs seats to be removed, which the core cannot do today.

## Files here

- [`adr.md`](adr.md): the question, the options, the decision, its consequences.
- [`shapes.md`](shapes.md): the tables, the types, the statechart, the routes with their permission word, which module may call which, the web shapes.

## How the code reads

Bodies are text lines, as in every area; fields on a line are tab-separated (`⇥` below). Hours are hundredths of an hour.

**The site lead**, on the phone:

```
POST /manpower/save        Idempotency-Key: k1
                           an empty first line: a new request
j1                         the job
2026-12-14,2026-12-15      the days
North side first           the note
⇥P⇥3⇥800⇥                  3 heads of position P for 8 h, anyone
⇥Q⇥1⇥800⇥ada               position Q for 8 h, the worker ada
→ 200  r1

POST /manpower/submit      r1        → 200  a1     the approval's id; the request is submitted
POST /manpower/save        r1 …      → 200  r1     an edit: a1 is closed, a2 is pending, the request is submitted
POST /manpower/withdraw    r1        → 200  r1     a2 is closed, the request is withdrawn
```

**The approver**, in the approvals area:

```
POST /approvals/pending              → a2 ⇥ manpower_request ⇥ r1 ⇥ …
POST /manpower/get         r1        → the request: job, days, note, status, who asked
POST /manpower/lines       r1        → its lines, each with every pack's fields under ext
POST /approvals/decide     a2 yes    → 200  a2 approved     the seats exist now
POST /approvals/decide     a2 no     → 200  a2 rejected     with a note line; no seat
```

**The planner** sees ordinary seats. Nothing in the planner knows a request made them:

```
POST /seats/list           j1        → three seats titled P with no worker, one titled Q held by ada, each on both days
POST /jobs/board           …         → j1: open_seats 3, issue open_seat
POST /manpower/lines       r1        → each line names the seats it became
```

**The approval engine** calls the request's rule inside the decision's transaction:

```rust
fn decide(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    …
    tx.run(DECIDE_SQL, &decision)?;
    if kind == manpower::KIND.key {
        manpower::decided(call, tx, &subject, yes)?;
    }
    Ok(format!("{id} {state}"))
}
```

**The request's rule** moves the state and seats the lines through the seats area, never by its own insert:

```rust
pub(crate) fn decided(call: &Call, tx: &mut dyn Tx, id: &str, yes: bool) -> Result<(), Fail> {
    let request = paired(call, tx, id)?;
    moved(call, tx, &request, if yes { RequestStep::Approve } else { RequestStep::Decline })?;
    if !yes {
        return Ok(());
    }
    let days = days(call, tx, id)?;
    for line in lines(call, tx, id)? {
        for worker in line.asked.seats() {
            let seat = seats::add(call, tx, &request.job, &line.title, worker, &days)?;
            tx.run(LINK, &[org(call.who), text(&line.id), text(&seat)])?;
        }
    }
    Ok(())
}
```

**The AC tests** drive the routes and read the seats:

```rust
#[test]
fn three_heads_of_a_position_become_three_open_seats_on_approval_and_none_before() {
    let request = ok(send(&works, "/manpower/save", LEAD, Some("k1"), "\nj1\n2026-12-14\n\n\tP\t3\t800\t"));
    let approval = ok(send(&works, "/manpower/submit", LEAD, None, &request));
    assert!(seats(&works, "j1").is_empty());
    ok(send(&works, "/approvals/decide", APPROVER, None, &format!("{approval} yes")));
    assert_eq!(seats(&works, "j1"), vec![open("P", &["2026-12-14"]); 3]);
}

#[test]
fn a_declined_or_withdrawn_request_changes_no_seat() { … }

#[test]
fn an_edit_to_a_submitted_request_closes_its_approval_and_asks_again() { … }
```

**The web** adds one screen and one card, both Blocks data:

```ts
mount({ root, read: { request: (id) => client.request(id) }, slots: { "pack-request": [{ pack: "Example", blocks }] } });
```

## What the design can count on

- A request holds one job, one or more days, one note and one or more lines. A line is a position (free text, suggested from the titles workers and seats already carry), a head count, hours, and optionally one named worker, which fixes its head count at one.
- The five states and the only moves between them are the statechart in [`shapes.md`](shapes.md). The phone needs Save, Send, Withdraw and, on a draft, Discard. A declined request shows the approver's note, and saving it sends it again.
- The approver sees who asked, the job, the days, the note and every line, and decides with Approve or Decline; Decline needs a note. An approver never sees their own request as theirs to decide (#143).
- After approval the request is read-only and each line names the seats it became.
- A pack's blocks sit in the `pack-request` slot of the phone screen; its field values ride on each line under `ext`.

## Slices

One PR. Each commit builds and passes its targeted tests.

1. **Tables and rule.** The migration, `queries/manpower.rs`, the core's `manpower.rs` with the status and step, and a test that holds the statechart.
2. **The request's routes.** `areas/manpower.rs` with `list`, `get`, `lines`, `save`, `submit`, `withdraw` and `discard`; `approvals::ask` and `approvals::close`; the example pack's extension on a request line. Tests: draft, submit, edit reopens, withdraw, a line's `ext`.
3. **Approval into seats.** `seats::add` taken out of `save`; `manpower::decided`; the call from `decide`; the refusals in [`shapes.md`](shapes.md). Tests: the three AC tests above, a named line, a job that ended, and the SQL against Postgres in a new server test file.
4. **Screens.** `web/src/request.ts`, the request's card in `approvals.ts`, the `pack-request` slot and the loader, matching the approved design at 390 and 1440.
