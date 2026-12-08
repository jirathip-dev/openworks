## Summary

Decision: in Approvals the daily report card now shows the same crew table as the report (Planned and Worked side by side, a Present / Absent chip per person, a Total row) as its main part (owner, q5650). Its open issues sit under it as a list, like the crew plan card. Work done and Photos are one small line each, not boxes. The rest stands as in q5644: the plan before the day, the actual at the end of it, one crew table in both, bulk add of unnamed rows, grouping by position or team, and the plan's small Issues list carried into that day's report.
Screens: the crew plan (by position, by team, just added with Undo, naming a row, empty, failed save), Approvals with the plan's issues and notification, and the daily report (empty with Fill from the plan, by position, by team, marking someone absent, failed tick), each at 1440 and 390, light and dark.
Open questions: none.

## Images (each at `-1440` and `-390`, plus `-dark-1440` and `-dark-390`)

| Image | Decision it shows |
|---|---|
| `request-position` | "Crew plan". Days, then "Planned crew": How many, Position, Hours a day and one filled "Add 5 × Rigger · 8 h" button. By position / By team. The table: Position · Count · Hours a day · Name, one row per person, under group rows "Rigger 5 · 5 · 40", "Helper 3 · 3 · 24", "Driver 1 · 1 · 4", named people first. An unnamed row shows its position and hours, and "+ name" in Name. Total 9 · 68. Then Issues: tick boxes, each with one grey line "Ana Silva · 7 Dec". On a phone each row reads Position, then hours on the right, then "Name …" under it. |
| `request-team` | The same rows grouped by team: Crew A, Crew B, then "No team" with every unnamed row. Same Total, 9 · 68. |
| `request-added` | Just after a bulk add: a green "Added 3 × Rigger · 8 h a day" with Undo. |
| `request-naming` | Tapping an unnamed row opens "Add a name": the row ("Rigger · 8 h a day"), a Name picker, Add name / Cancel and a red "Remove this line" (asks first). Naming keeps position and hours. Tapping a named row opens the same sheet to change Position or Hours a day. |
| `request-empty` | A new plan: the bulk add, the table's "No one yet." and "No issues." above New issue. |
| `request-failed` | A failed save: one red line at the top, "Not saved: no connection." |
| `approvals-issues` | Approvals with both cards. The crew plan card: a "2 open issues" tag, a table of Position · Count · Hours a day · Named with Total 9 · 68, then "Issues · 2 open" and the list. The daily report card (Mon 14): a "2 open issues" tag, then the report's own crew table, one row per person grouped by position, Planned h and Worked h side by side, a Present / Absent chip, Total 10 · 68 · 65.5; then "Issues · 2 open" as a list; then one line "Work done · Frames on the north wall, bays 1 to 3" and one line "Photos · 4". The notifications read "2 open issues: Need a crane on Tue 15; Short 2 riggers" and "Mon 14 Dec · 2 open issues" in amber. |
| `report-empty` | A new daily report: a small "Plan: 9 people" card with a filled "Fill from the plan" button, the bulk add, and "No one yet.". The plan's open issues for the day are already in Issues, tagged "Request". |
| `report-position` | After filling: Position · Count · Planned h · Worked h · Name · On site. Each row has its planned hours from the plan and its worked hours; Ben Okafor is "Absent" with 0 worked, an extra helper (Mia Chen) has no planned hours. Group rows and Total add both: Planned 68, Worked 65.5. Issues: the two from the plan ("Request · Ana Silva · 7 Dec"), one ticked here, and the report's own "Rain 10:00 to 11:30". |
| `report-team` | The same rows by team, same totals. |
| `report-absent` | Tapping a row opens it: "Rigger · planned 8 h", On site (Present / Absent), Worked, Name, Save, and "Remove this line". |
| `report-failed` | A tick that did not save goes back to unticked, with "Not saved. Tick it again." |

## Behaviour for impl

- One row is one person (Count 1). A bulk add of N appends N unnamed rows with that position and hours; Undo removes exactly those rows if none was named since.
- Naming a row keeps its position and hours. Remove is in the row's sheet (and a swipe on a phone), and asks first.
- Grouping by position or team only reorders the same rows; group subtotals and the Total are the same either way. Team grouping puts rows with no person, or no team, under "No team", last. The grouping is the viewer's, per screen; position is the default.
- The plan asks for people and hours a day only: no work hours or OT (those stay in a pack).
- Report: Fill from the plan (shown while the report has no rows) copies the approved plan's rows for that job and day, each Present, with Planned and Worked set to the plan's hours. Planned is always the approved plan's figure (blank for an extra person); Worked sums the report's rows. Absent sets Worked to 0.
- Issues are one thing on the job (text, open or done, who and when, from a plan or a report). The report for job J and day D lists the open issues of J's plan for D plus its own; ticking one anywhere closes it everywhere, and one ticked on a report stays on that report, ticked. A tick that fails to save goes back with the field's error.
- The approval and its notification show the plan's open issues. The report's approval card uses the report's crew table read-only (no tapping a row, grouped by position) with its open issues under it; the planner's job panel lists them as open issues (not drawn: the same list, read only).
- A report row may have no person yet: that is the migration the issue notes, impl's call.

## How it is made

- `screens.mjs` builds each state as Blocks screen data; `build.mjs` draws them with Blocks v2.2 (the version openworks pins) on the openworks look of `../default-screens`, light and dark. Blocks parts only: a `form` and primary `button` for the bulk add, `chips` for the grouping, a `table` with group rows, sum totals and toned tag cells for the crew, `modal`s for a row, a `toast` and `button` for Undo, a `card` with a `config` of checks and a `form` for Issues. Nothing is a stand-in.
- Redraw: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/crew-lines/build.mjs`.

## blocks check

`blocks check --all` on the 12 screens (approvals redrawn for q5650) (in a scratch folder with a `.blocks/guard.json` listing them, as the repo has none): **12 screens checked: 0 new errors, 0 known, 0 ignored, 0 warnings. PASS.**

The older `request-line-*` and `report-fill-*` renders still in the design folder are from the earlier rounds and no longer apply.

## Renders

`306-crew-lines/` at 352ae0e
