# ADR: inspections as a copied checklist, with one pack entry and one print shape

## Summary

Decision: Starting an inspection copies the template's items into it, so a later template edit cannot reach it. An inspection is started, then finished by its inspector with a signature file, and never changes after. A pack adds item kinds, checklists, one check run on every answer (fine, flagged or refused) and print templates through one new entry in its bundle. The report prints from one template over one data shape, declared once in the core and kept as JSON in `contract`.
Slices: one PR, seven commits: (1) core rules and the pack entry, (2) templates, (3) inspections with answers, photos, finish and the Today line, (4) the text print and its data shape, with the print renderer moved out of daily reports and shared, (5) the example pack's kind, checklist, check and print, (6) the PDF file, (7) the screens the design stage draws.
Open questions: one. Nothing in openworks draws a PDF or holds a letterhead today: both are #139's, queued behind #137 and #133, and #303 needs them too. My default: the PDF pipeline with the letterhead becomes its own issue ahead of all three, and this issue's impl starts once it is merged; slice 6 is then one call into it. The other way is to build it inside this issue: say so and I add its design here.

## Question

How does the core hold a site inspection so that a template edit never reaches a started one, a finished one never changes, a trade's own kinds, checklists, limits and report layout stay in its pack, and the signed report comes out as a PDF?

What is there today, read at the branch's head:

- Templates: `plan_templates` keeps a plan as text and `replace-from-template` copies it into the job.
- Photos: a daily report stores each through the host's files and keeps a row tying the file to the report.
- Signature: an approval takes a signature as the id of a stored file.
- Prints: the daily report prints as plain text from `templates/daily_report.txt`, through a small renderer private to `areas/reports.rs`. A pack's `Print` is listed by `Openworks::prints()` and rendered by nothing.
- PDF and letterhead: none. The job order prints as plain text with no template; an org holds its name and no letterhead. #139 specifies both and is not built.
- `contract/` is empty.
- A pack's code runs in three places: an extension on a read, a hook that sees a write's operation name and raw body, and its own routes.

## Options

**A template edit must not reach a started inspection.**

1. Keep every version of a template as rows; an inspection points at one. Nothing is copied. Every read of an inspection joins through the version, and a pack's checklist, which is code, would need rows too.
2. Copy the items into the inspection at start. A template is then one row that is simply overwritten; the inspection keeps the name and version it came from. This is what plans already do.

**A pack's check on an answer.**

1. The existing `before_commit` hook. It can refuse, but it sees only the raw body, and it cannot flag: it has nowhere to write.
2. Limits as fields on the item (a lowest and a highest number). Simple, but it puts a trade's limits in the core's schema, which the issue rules out, and covers numbers only.
3. A check function the pack registers, called with the typed answer, that says fine, flagged or refused with its own message.

**The PDF.**

1. Draw it in this issue with a hand-written writer and no dependency, as the export writes its zip. Text in the built-in PDF fonts covers Latin letters only; any other script needs an embedded font and text shaping, which is the larger half of a PDF library.
2. Draw it in this issue with a PDF library. That is the dependency #139 already makes an owner ask, taken here first, with the letterhead, font and image handling designed inside an inspections ADR.
3. Let the browser print an HTML page to PDF. No dependency and any script, but no stored file, no stable bytes, and it parts ways with #139, where a route returns the PDF.
4. One shared pipeline, built once ahead of the three issues that need it; this issue hands it a template and data.

## Decision

1. **Copy at start.** `start` writes the inspection and one row per item, copied from the org's template or the pack's checklist. The inspection records the template's key, name and version. Saving a template overwrites it and raises its version.
2. **One row per item holds its answer, note and flag.** Photos are rows tying a stored file to an item, as a daily report's are.
3. **Two states.** Started, then finished; a started one can be discarded by hand. Every write goes through one statement that matches a started inspection only, so nothing changes a finished one.
4. **Finish is the inspector's, with a signature file.** The signature is the id of a stored file, as an approval takes one. It is not an approval: an inspector signs their own work, which the approval rules of #143 forbid. A pack that wants a countersignature asks for an approval with the inspection as its subject. Finish needs every item answered; a flag does not stop it.
5. **A kind is a key and one of four answer shapes**: a choice from a list, a number, text, a photo. The core has four kinds; a pack adds its own on the same shapes, so a screen draws any kind without pack code.
6. **A check is a pure function.** It gets the checklist, item, kind, typed answer and note. Refused: the write fails with the pack's message and nothing is kept. Flagged: the answer is kept with the message beside it, shown on the item and in the report. The next answer to that item runs the checks again.
7. **One new field on the pack bundle**, `inspecting`, holds kinds, checklists and checks. The print uses the `Print` a pack already brings, for the record `inspections`; the caller names its key, and with none the core's template prints.
8. **One renderer, one declared shape.** The template renderer moves out of the daily report's file and is shared. The report's data shape is a constant in the core, where a pack author can read it; contract/prints/inspection_report.json is that shape as JSON, and a test holds the two equal.
9. **Templates need Settings; the rest needs Write or Read.** A role that reaches only its own records reaches the inspections it is the inspector of.
10. **The PDF is option 4.** This issue builds everything up to the text print and the data shape, and its `report` operation is one call into the shared pipeline.

## Consequences

- An inspection never reads its template again. A pack removed after a start leaves its inspections readable; answering an item of a kind nobody holds any more is refused.
- A check cannot read the store, so a limit that differs by org cannot be checked yet. Giving a check a transaction and its own declared queries is a later change that adds to the type.
- A number answer is kept as typed and handed to a check as a float. The core does no arithmetic on it.
- Finish has no "not applicable" for a number, text or photo item. A template author who wants an optional question makes it a pass, fail or not-applicable item.
- Left out, because the issue does not ask: starting an inspection for another person, reopening a finished one, retiring a template (#138 covers retiring in general), and an event payload in `contract`.
- Until the pipeline exists the PDF does not, and this issue's acceptance cannot be met in full. The queue has to say so: #302 blocked on the pipeline issue. The design stage does not wait.
- The standalone server has no route that reads a stored file back. A photo's content and the export's zip have that gap today; the PDF would too. It is the pipeline's to close, not this issue's.
- Permissions are today's five words. #133 will move inspections to named rights with every other area.
- `today.rs` and the export's table list in `schema.rs` each take a few lines here, and #303 will add its own beside them: expect one update round between the two.
- The daily report's print does not change; its two golden files are the proof.

## What the PDF pipeline must give

This is the body of the issue I propose, carved from #139, which keeps only the job order's own template and route.

- One call: a print template, its data, the org's letterhead and the host's files in; PDF bytes out. An image field draws the stored picture; a photo it cannot read prints its file name instead of failing.
- Text in whatever script the org writes, not Latin letters only.
- The same bytes for the same input, so a fixture test can hold them.
- The letterhead per org as #139 words it: an image, a name and address lines, set with the Settings word; with none, the org's name.
- How the bytes come back: a stored file's key as the export answers today, or a route that returns them. One answer for inspections, job orders and deliveries.
- What encoding a stored image is read in. A request body is text today, so a photo reaches the files as whatever text the client sent.
- Its PDF writer is a new dependency, and so the owner's call, as #139 says.

## `.drover/arch.toml`

No hot file is converted. Every new file lands in a folder that is collected already: `migrations`, `templates`, the core's `src`, the database crate's `queries`, the app crate's `areas` and `tests`. `contract` gets its first file; the impl lane declares the folder one file per print in the same PR:

```toml
[[collect]]
dir = "contract/prints"
glob = "*.json"
```
