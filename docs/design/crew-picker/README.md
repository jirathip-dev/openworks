## Summary

Decision: tapping an open seat opens a "Seat a Rigger" picker with a search box. Each person shows the chip their seat would get (✓ valid, ⚠ expires during job, ✕ not valid), judged on the job's days. Their reasons and any booking on those days are written out in full and wrap on a phone. Anyone can still be seated.
Every job row gets a documents chip that counts seats: "✓ all valid", "⚠ 2 expire during job", "✕ 2 not valid, 2 expire during job", or "no one seated". Colours are never named in words, and every chip has an icon.
Screens: the picker (filled and empty), the planner table with a Documents column, and the month view's day list, each at 1440 and 390.
Open questions: none.

## Images

| Image (at `-1440` and `-390`) | Decision it shows |
|---|---|
| `png/picker-owner` | The job panel for Install, Bay 4 (Mon 14 Dec to Fri 18 Dec). Tapping "Open seat · Rigger" opens "Seat a Rigger · Install, Bay 4": a modal on a computer, a bottom sheet on a phone. The top line names the types a Rigger needs and the job's days, and says "Anyone can be seated: the chip informs, it never blocks." Under it is a search box (name or crew) that filters the list as you type. Each person gets a card: name, chip, crew (or "No crew"), then one line per failing document, each starting with ✕ or ⚠ ("✕ Rigging missing", "⚠ Working at height expires Wed 16 Dec, during the job"). A person who works on another job on these days gets a **Booked** line ("Booked on Inspection, Library, Tue 15 Dec to Thu 17 Dec"). It is only a mark: they can still be seated. Lines wrap at 390 and are never cut off. Each card has a "Seat" button. The order is valid, then expires during job, then not valid. Within each group, free people come before booked ones, then by name. People already seated on this job are left out. |
| `png/picker-empty` | No one is left to seat. The picker drops the search box and says "**No one is left to seat.** Everyone else in Northgate Works is already seated on Install, Bay 4. Add people in Crew and equipment." The panel behind it is the same fixture as above. Only the picker's state changes. |
| `png/job-rows-table-owner` | The planner table gets a "Documents" column after Status: "✓ all valid", "⚠ 1 expires during job", "⚠ 2 expire during job", "✕ 2 not valid", "✕ 2 not valid, 2 expire during job", or grey "no one seated". Start and End become one "Days" column in the shared format ("Mon 14 Dec to Fri 18 Dec"), and rows are in start-day order. On a phone, the chip sits on the row's second line. |
| `png/job-rows-month-owner` | The month view's day list (Wed 16 Dec, 4 jobs) shows the chip on each job row. The badge has room for 20 characters, so amber-only rows read "⚠ expires during job" and the line under the job gives the count ("Crew D · ⚠ 2 seats expire during job"). A row with seats not valid shows "✕ 2 not valid" and adds the amber count on that line. |

## What changed in this revision (owner's notes, q5621)

1. Colours are never named as words: "2 amber" is now "2 expire during job".
2. Search box added. People with another job on these days are marked **Booked**.
3. At 390, reasons wrap and are never cut off. In Blocks v2.2, a row's subtitle is always cut to one line, so each person is now a `card` with a `text` block, which wraps. The empty state is drawn.
4. Every chip has an icon: ✓ valid, ⚠ expires during job, ✕ not valid. The icon is part of the badge text because a Blocks badge has no icon field, which also keeps the chips readable in greyscale. The same words appear everywhere: "valid", "expires during job", "not valid". The planner's top figure now reads "seats expire during job", in line with "seats not valid".
5. Dates use one format: "Mon 14 Dec to Fri 18 Dec", in the job facts, the picker, reasons, bookings and the table's Days column. The month grid's row names ("14 Dec") label weeks, not days, so they stay as they are.

For impl: the seat chip from #307 and the document chip from #361 (`web/src/documents.ts`) should use the same icon text and words, so the chip looks the same everywhere.

## How it is made

- `screens.mjs` builds each screen as Blocks data. `screens/` holds the output, `<screen>.<state>.json`, for impl's builder tests. It uses only Blocks kinds: a `modal` with a `form` (one `search` field whose `filters` is `candidates`) and a `list` of `card`s. Each card has a `badge`, a `text` (markdown) block for its reasons and booking, and a `button` with `action: "seat-person"` and `seat`/`worker` values. The table uses a `tone` cell and the month row a `badge`. No stand-ins, and no CSS beyond `../default-screens/openworks.css`.
- `judge` is #307's rule on the job's days. A document that is missing, already expired, or expires on or before the start day is not valid. One that expires after the start day and on or before the end day expires during the job. Anything else is valid. A person's chip is the worst of the seat's required types, the same rule as the seat chip, so the picker shows what the seat would show.
- `requirements` counts filled seats that are not valid and seats that expire during the job. Open seats are not counted. The chip shows ✕ when any seat is not valid, ⚠ when some expire during the job and none is invalid, and ✓ when every filled seat is valid. In the table, a mixed job shows both counts.
- "Booked" means the person is on another job whose days overlap this job's days.
- Drawn with Blocks **v2.2**, the version openworks pins. To redraw: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/crew-picker/build.mjs`.

## blocks check

`blocks check --all` ran on the four screens in `screens/`. The repo has no `.blocks/guard.json`, so it ran from a scratch folder with a guard naming them: **4 screens checked: 0 new errors, 0 known, 0 ignored, 0 warnings. PASS.**

The first run flagged two things, both fixed:
- `lint/label-long` on the month badges "⚠ 1 expires during job" (22 characters, the limit is 20). The count moved to the row's line.
- `lint/empty-state` on the empty list. It now has a text block.

## Notes for impl

- The picker computes each person's chip with the same function that builds the seat chip, given the seat's required types and the job's days. The AC's test can compare the two for every candidate.
- An open seat has no chip, as in #307.
- Booked people are only marked. Nothing stops them from being seated.

## Renders

`351-crew-picker/` at 7ecdc47
