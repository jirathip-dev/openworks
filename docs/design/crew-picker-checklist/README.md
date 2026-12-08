## Summary

Decision: the "Seat a Rigger" picker loses its intro. It shows a search box, then one checklist grouped by crew (each header has the crew's name and count). Each person takes one line: tick, name, a ✓ ⚠ ✕ chip and a "booked" tag. Ticking people brings up "N selected · Seat" at the top. Tapping a ⚠ or ✕ row opens the person's reasons as short chips. The empty state is one line.
Screens: the picker (list, two ticked, reasons open, empty), each at 1440 and 390, light and dark.
Open questions: (1) Should one picker seat several people at once? Recommended: yes, ticks fill this title's open seats in order, and ticking more than there are open seats gets a short "1 open seat" refusal. (2) Blocks draws the table's tick box at 16 px, under its own 44 px tap rule. Should I file that in Blocks?

## Images

Every image comes in four versions, `-light-1440`, `-light-390`, `-dark-1440` and `-dark-390`, all in `png/`.

| Image | Decision it shows |
|---|---|
| `png/picker-list-*` | The picker for the open Rigger seat on Install, Bay 4. The title is "Seat a Rigger · Install, Bay 4", with no intro under it. The search box (name or crew) filters the list. The list is Blocks' table with row ticks. Each crew is a group with its name and count ("Crew A 2", "Crew B 3", "Crew C 2", "No crew 1"); crews go A to Z, with "No crew" last. One line per person: tick, name, the chip (✓, ⚠ or ✕ alone, in its colour) and a grey "booked" tag when they work another job on these days. Within a crew the order is ✓, then ⚠, then ✕, free people before booked ones, then by name, as today. Rows with a ⚠, a ✕ or a booking have a chevron, and tapping one opens its reasons. People already seated on this job are left out, as today. |
| `png/picker-ticked-*` | Marco Bianchi and Mei Lin are ticked. The bar at the top reads "2 selected", with "seat" and "clear" beside it. The header tick shows a dash, meaning some rows are ticked. The fixture has two open Rigger seats, so two ticks fill both. |
| `png/picker-why-*` | Tapping Tomás Reyes' ✕ row opens a sheet with his name. It has one row per reason, each a short chip: "Rigging ✕ Missing"; "Working at height ⚠ During job · Wed 16 Dec"; "Inspection, Library Booked · Tue 15 Dec to Thu 17 Dec". The other chip words are "✕ Expired" and "✕ Before job", each with its date. There are no sentences. On a phone it is a bottom sheet over the picker. |
| `png/picker-empty-*` | No one is left to seat. The picker drops the search box and the list and reads "No one left to seat." |

## What changed from #351's picker

- The intro (which types a Rigger needs, the job's days, "Anyone can be seated: the chip informs, it never blocks.") is gone, along with the empty state's second and third sentences.
- The 3 to 4 line cards (name, chip, crew, one sentence per failing document, the booking sentence, a Seat button) become one checklist row each. The crew moves into the group header. The reasons move to the tap sheet.
- The chip in the picker is the bare icon (✓ ⚠ ✕). The job panel's seat chips ("✓ valid", "⚠ expires during job", "✕ not valid") are not changed.
- What a person's chip is, who counts as booked, and the order all stay as they are. People who are not valid can still be ticked and seated.

## For impl

- `web/src/documents.ts` `picker` builds a `table` (`select` with one bulk action, `filter: false`, `group` rows per crew) under the same `search` form. `pick`'s card and its `why` sentences are replaced by a row and a reasons `modal` per person (`why-<worker>`), opened by the row's `tap.sheet`. ✓ rows with no booking have no tap.
- The bulk action sends `{rows: [workers]}`. Pending open question 1, it seats each ticked worker into this title's next open seat by sending today's `seat-person` once per worker, so each seat is filled the same way as before.
- The column headers (Name, Docs, Booked) are not drawn in the picker. The sort select and the "columns" menu are the table's own controls, which Blocks always draws. They are left as they are rather than added to with CSS.
- The fixture adds a second open Rigger seat (s5) and three people (Dara Pich, Kofi Mensah, Mei Lin) so each crew has more than one row. Tomás Reyes now has no Rigging, so his sheet shows all three kinds of reason. The job panel behind the picker is the #351 one without its explaining note.

## How it is made

- `screens.mjs` builds each state as Blocks screen data. `screens/picker.<state>.json` holds the output. It uses only Blocks kinds: `modal`, `form` with `search`, `table` with `select` and `group` rows, `tone` cells, `list` rows with `badge` and a `text`. There are no stand-ins and no CSS beyond `../default-screens/openworks.css`.
- `build.mjs` draws each state light and dark at 1440 and 390 with Blocks' shot harness. For the ticked state, a capture script clicks the two tick boxes before the shot, because the harness can only tap blocks by id, not table rows. Drawn with Blocks **v2.2**, the version openworks pins: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/crew-picker-checklist/build.mjs`.

## blocks check

The repo has no `.blocks/guard.json`, so the check ran from a scratch folder whose guard names the four screens and `openworks.css`.

- `blocks check --all`: **4 screens checked: 0 new errors, 0 known, 0 ignored, 0 warnings. PASS.**
- `blocks check --all --render` (extra, run to compare): 92 findings. Most are already there in the house look and the harness, and #351's picker screens show the same kinds (31 findings over 2 screens): buttons under 44 px (close, Open job order, Edit job), the modal drawn over the page (`render/overlap`), and one `css/raw-colour` in `openworks.css`. The new kinds come from Blocks' own table: the row tick box (`input`, 16 by 16 px) and the sort `select`. That is open question 2.

## Renders

`375-crew-picker-checklist/` at 9c1c488
