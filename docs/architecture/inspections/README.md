# Inspections

## Summary

Decision: Starting an inspection copies the template's items into it, so a later template edit cannot reach it. An inspection is started, then finished by its inspector with a signature file, and never changes after. A pack adds item kinds, checklists, one check run on every answer (fine, flagged or refused) and print templates through one new entry in its bundle. The report prints from one template over one data shape, declared once in the core and kept as JSON in `contract`.
Slices: one PR, seven commits: (1) core rules and the pack entry, (2) templates, (3) inspections with answers, photos, finish and the Today line, (4) the text print and its data shape, with the print renderer moved out of daily reports and shared, (5) the example pack's kind, checklist, check and print, (6) the PDF file, (7) the screens the design stage draws.
Open questions: one. Nothing in openworks draws a PDF or holds a letterhead today: both are #139's, queued behind #137 and #133, and #303 needs them too. My default: the PDF pipeline with the letterhead becomes its own issue ahead of all three, and this issue's impl starts once it is merged; slice 6 is then one call into it. The other way is to build it inside this issue: say so and I add its design here.

## Files here

- [`adr.md`](adr.md): the question, the options, the decision, its consequences, what the PDF pipeline must give, the `arch.toml` lines.
- [`shapes.md`](shapes.md): the tables, the core types, the operations with their bodies, the report's data shape and template.

## How the code reads

### A pack adds to inspections

One new field on `Pack`. The print is the `Print` a pack already brings, for the record `inspections`.

```rust
pub fn pack() -> Pack {
    Pack {
        inspecting: Inspecting {
            kinds: vec![ItemKind { key: "example.percent", takes: Takes::Number }],
            checklists: vec![HANDOVER],
            checks: vec![within],
        },
        prints: vec![Print { key: "example.inspection", record: "inspections", template: SHORT }],
        ..the five fields it has today
    }
}

const HANDOVER: Checklist = Checklist {
    key: "example.handover",
    name: "Handover",
    version: 1,
    items: &[
        Item { key: "clear", kind: "pass_fail", label: "Area left clear", guidance: "" },
        Item { key: "filled", kind: "example.percent", label: "Store filled, %", guidance: "Read the gauge" },
        Item { key: "seen", kind: "photo", label: "Photo of the area", guidance: "" },
    ],
};

fn within(answered: &Answered) -> Finding {
    match (answered.kind, answered.answer) {
        ("example.percent", Answer::Number(n)) if !(0.0..=100.0).contains(&n) => {
            Finding::Refused("a percent is from 0 to 100".to_owned())
        }
        ("example.percent", Answer::Number(n)) if answered.checklist == "example.handover" && n < 20.0 => {
            Finding::Flagged("under 20%: tell the site lead".to_owned())
        }
        _ => Finding::Fine,
    }
}
```

A pack kind names one of four answer shapes (`Takes`), so the default screen draws it with no pack code. A check is a plain function: it sees the checklist, the item, the kind, the answer and the note, and nothing else.

### A caller over the routes

Bodies are lines, as everywhere; `⇥` is a tab.

```text
POST /inspection-templates/save   "", "Weekly walk", "fence⇥pass_fail⇥Fence closed⇥Walk the whole line",
                                  "depth⇥number⇥Depth, m⇥", "gate⇥photo⇥Photo from the gate⇥"      → t1 (version 1)
POST /inspections/start           "site", s1, t1                                    → i1   (Idempotency-Key)
POST /today/get                   from, to                                          → … "inspection⇥i1⇥Weekly walk"
POST /inspections/answer          i1, "fence", "fail", "Chain missing at the gate"  → ""   (no flag)
POST /inspections/answer          i1, "depth", "1.25", ""                           → ""
POST /inspections/photo-add       i1, "gate", "gate.jpg", <content>                 → f1
POST /inspection-templates/save   t1, "Weekly walk", …other items…                  → t1 (version 2); i1 keeps its three items
POST /files/attach                "inspections/i1/signature", "sign.png", <content> → f2
POST /inspections/finish          i1, f2                                            → i1
POST /inspections/answer          i1, "depth", "2", ""                              → 400 invalid: inspection i1 is finished and does not change
POST /inspections/print           i1                                                → the report as text, from the core's template
POST /inspections/print           i1, "example.inspection"                          → the same data through the pack's template
POST /inspections/report          i1                                                → the PDF's file key (slice 6)
```

With the example pack installed:

```text
POST /inspections/start    "site", s1, "example.handover"   → i2
POST /inspections/answer   i2, "filled", "140", ""          → 400 invalid: a percent is from 0 to 100   (nothing kept)
POST /inspections/answer   i2, "filled", "12", ""           → "under 20%: tell the site lead"           (kept, flagged)
POST /inspections/answer   i2, "filled", "60", ""           → ""                                        (the flag is gone)
```

### The area's own code

The handler reads the body, asks the core's rules, then writes. The rules are pure and live in the core; the area holds no rule of its own.

```rust
fn answer(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, item, answer, note] = lines(call.body)?;
    let inspection = reached(call.who, tx, id, Word::Write)?;
    step(id, &inspection, InspectionStep::Answer)?;
    let kept = first(tx.run(ITEM, &[org(call.who), text(id), text(item)])?)?;
    let kind = call.inspecting.kind(&plain(kept.get(KIND))).ok_or_else(no_kind)?;
    let read = kind.takes.read(answer).map_err(Fail::Invalid)?;
    let asked = Answered { checklist: &plain(inspection.get(TEMPLATE)), item, kind: kind.key, answer: read, note };
    let flag = call.inspecting.check(&asked).map_err(Fail::Invalid)?;
    tx.run(ANSWER, &[org(call.who), text(id), text(item), text(answer), text(note), text(&flag), Value::Int(call.at)])?;
    changed(tx.run(TOUCH, &[org(call.who), text(id)])?)?;
    Ok(flag)
}
```

`step` asks the core's statechart and refuses with `inspection i1 is finished and does not change`. `TOUCH` holds the same rule in the statement: it matches a started inspection only, so a write that lands on a finished one rolls back, as `EDIT` does for an approved daily report.

Today gains one loop, over the caller's started inspections:

```rust
for inspection in tx.run(MINE, &[org(who), text(&who.person.0)])? {
    items.push(vec![text("inspection"), cell(&inspection, 0), cell(&inspection, 1)]);
}
```

## Statechart

```mermaid
stateDiagram-v2
    [*] --> started: start (on a site or a job, from a template; its items are copied in)
    started --> started: answer, add a photo (each answer runs the packs' checks)
    started --> finished: finish (its inspector only, with a signature file, every item answered)
    started --> [*]: discard (by hand; the stored files stay)
    finished --> finished: print, report
```

An item is answered when it has an answer, or, for a photo item, a photo. A flag does not stop a finish; a refusal is never stored. A template has no states: each save raises its version by one.

## Module boundaries

| Module | Holds | May call |
|---|---|---|
| openworks-core/src/inspection.rs (new) | status and steps, the four kinds, reading an answer, the pack's `Inspecting`, the report's shape | the core only |
| openworks-core/src/print.rs (new) | `Shape`, the type a print's data shape is declared in | the core only |
| openworks-db/src/queries/inspections.rs (new) | every SQL statement on the four tables | nothing |
| openworks/src/areas/inspection_templates.rs (new) | `list`, `save` | core, db, `crate::clients`, `crate::projects` helpers |
| openworks/src/areas/inspections.rs (new) | the eleven operations | the same, plus `crate::files::store`, `crate::jobs::job`, `crate::print` |
| openworks/src/router/print.rs (new) | the template renderer, moved from `areas/reports.rs`; later the PDF | core |
| `openworks/src/areas/today.rs` | one more loop | `openworks_db::inspections::MINE` |
| `packs/example` | one kind, checklist, check and print | core only |
| web/src/inspection.ts (new) | the screens | Blocks, `shell.ts` |

No area calls areas/inspections.rs. The router fills `call.inspecting` and `call.prints` from the packs, as it fills `call.approvals` today. Shared files this PR edits by a few lines each: `pack.rs`, `declaration.rs`, `router.rs`, `today.rs`, `schema.rs` (four export tables), `reports.rs` (loses its renderer), and in `web` the `today.ts`, `mount.ts`, `index.ts` and `shell.ts` the design stage needs.

## Slices and their tests

| Slice | Builds | Test (in crates/openworks/tests/inspections.rs unless named) |
|---|---|---|
| 1 | the two new core files, `Pack.inspecting`, `Call.inspecting`, `Call.prints`, build refuses a key held twice | a pack kind named `number` is refused at build |
| 2 | migration, queries, `inspection_templates` area, export tables | a saved template lists with its items and version; a pack's checklist lists beside it and cannot be saved over |
| 3 | `inspections` area, Today line | **template versioning**: an edit after start changes no started inspection, the next start gets the new items and version; **answering and photos**; **finish with signature then read-only**; `tests/today.rs`: the inspector's Today, nobody else's |
| 4 | renderer moved, templates/inspection_report.txt, `print`, contract/prints/inspection_report.json | a golden print; **the data shape in `contract`**: the file is the declared shape as JSON, and a template naming every field of the shape prints; the daily report goldens pass untouched |
| 5 | example pack | `packs/example/tests/pack.rs`: **a pack check flagging a value**, and refusing one; the pack's print |
| 6 | `report` | the PDF pipeline's own fixture test, on a finished inspection |
| 7 | screens | as the design stage sets them |
