## Summary

Decision: a daily report gets a "Tomorrow plan" section under Work done. It lists the job's tasks in planner order, each with a tick box and its planned day counted from the report's work day ("Tomorrow", "In 2 days", "2 days late"). Ticking a task opens its own optional Note line; unticking it hides the line and drops the note. One "Note for the plan" sits under the list. The PDF prints the ticked tasks as an Activity, Planned, Notes table ("-" for an empty note), with the general note under it. A report saved before this has no plan and prints no Tomorrow plan section.
Screens: the report form with three tasks ticked, the same form with nothing ticked, and the PDF's activities and Tomorrow plan, each at 1440 and 390.
Open questions: (1) openworks has no "today's activities" with notes yet. The PDF draws them from the report's progress lines (Activity, Progress, Notes) as context. Is that the table you mean, and should each activity get the same Note line? (2) A task that is already under way on the work day, with planned days left after it, reads "Under way" here. OK?

## Images

| Image | Decision it shows |
|---|---|
| `report-plan-filled-1440.png`, `report-plan-filled-390.png` | The Tomorrow plan under Work done. Each task is a tick box with its planned day under its name: "2 days late · planned Sun 29 Nov to Mon 30 Nov", "Tomorrow · Wed 2 Dec", "In 2 days · Thu 3 Dec", "In 6 days · Mon 7 Dec". A ticked task has its own Note line right under it (empty: "Note for this task (optional)"). The "Note for the plan" is the last line. The footer says that Planned counts from the work day. |
| `report-plan-empty-1440.png`, `report-plan-empty-390.png` | Nothing is ticked, so no task shows a Note line. Unticking a task looks like this: its note is gone, and it is not kept to come back on a re-tick. The general note is still there. |
| `report-pdf-1440.png`, `report-pdf-390.png` | The PDF's content: Today's activities as it is now drawn, then the Tomorrow plan table (Activity, Planned, Notes; "-" where a ticked task has no note) and "Note: …" under the table. The report's work day is Tue 1 Dec and it is printed Thu 3 Dec, yet Planned still reads "Tomorrow" and "2 days late": it is counted from the work day, never the print day. |

## Decisions for impl

- Planned uses the task's planned days in the planner (the job's start plus the task's start offset, for its days), against the report's work day W:
  - A task that starts after W reads "Tomorrow" when it starts on W+1, else "In N days".
  - A task whose last planned day is before W+1 reads "N days late", where N = (W+1) − its last day.
  - Anything else reads "Under way" (open question 2).
  - On the form the phrase is followed by its date. In the PDF only the phrase prints.
- The list holds the job's live tasks (not archived), in planner order. A job with no tasks shows the line "This job has no tasks yet; add them in the planner." in place of the list.
- The plan is part of the report: it is saved and versioned with the report and printed by its print template. The template's data gains a `plan` list (activity, planned, notes, with "-" already filled in) and a `plan_note`, recorded in `contract`. With no plan rows and no plan note, the section is left out, so older reports print as before.
- On screen this is a Blocks `config` form. A `toggle` drawn `as: "check"` stands for each task, with its planned phrase as the field's `doc`. A `text` Note follows each task, shown only while its tick is on (`show: {get: plan-<task>}`). A plain form hides `doc`, which is why the plan uses `config`.

## Stand-ins

None on the form. The PDF image is a sketch of the printed page's content drawn with Blocks' table. The real PDF comes from the server's print template, so the table's "N rows" count and "columns" control are on-screen chrome that does not print. This is not a gap in Blocks, so nothing was filed.

## Checks

- `blocks check` could not run: this repo has no `.blocks/guard.json` yet (#311 adds the guard). It exits 2 with ".blocks/guard.json: not found".
- Blocks' harness in check mode (`web/shot/cli.ts --check`) ran on all three screens at 1440 and 390 with the openworks look: exit 0, no faults.
- Drawn with Blocks' own CSS only (`css(gated(pair), style)` from `default-screens/look.mjs`), with no stand-in CSS. Blocks checkout at `a2f0b9047`.
- To redraw: `BLOCKS=<a blocks checkout with web/node_modules> node docs/design/tomorrow-plan/build.mjs`. `screens.mjs` holds the screen data and the `.json` files are its output.

## Renders

`308-tomorrow-plan/` at 36d5d5a
