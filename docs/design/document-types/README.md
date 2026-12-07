## Summary

Decision: document types are a section on Crew and equipment. An Owner or documents-right holder adds a type in a field at the foot, drags to reorder, and taps a type to rename it in place or retire it. Retiring shows an Undo instead of asking first. The planner's job panel lists what every seat needs, then each seat title that needs more; the rest are folded into one "nothing more" line. Picked chips carry a tick, and status chips carry ✓ ! × beside the words valid, expires during job, not valid.
Screens: the types list as an Owner, while renaming with an Undo showing, with no types yet, and read only; the job panel, its required-documents box, and a job with nothing required. Each is drawn at 1440 and 390.
Open questions: none. Two Blocks gaps are drawn as marked stand-ins until Blocks fixes them: the tick on picked chips (blocks#771) and the icon on status chips (blocks#772).

## What changed in this revision (owner's notes on q5619)

1. The two server rules stand: retire and restore a type, and saving types under the documents right.
2. Empty states are drawn: `types-empty-*` and `job-required-empty-*`.
3. Picked chips show ✓ as well as the fill. Seat titles that need nothing more fold into one line, in the panel and in the box. On a phone the box now shows 12 chips, not 24.
4. Rename is in place, with no box and no browser prompt. Retire sends at once and offers Undo. The old rename and add boxes and the Retire confirm are gone, and Add is a field at the list's foot.
5. Across the document screens there is one set of status words, valid, expires during job and not valid, each with ✓, ! or ×. There is one date format, `Mon 14 Dec to Fri 18 Dec`. See Notes for impl.

## Images

| Image (at `-1440` and `-390`) | Decision it shows |
|---|---|
| `png/types-owner` | Crew and equipment as an Owner or documents-right holder. "Document types" sits beside Crews and People, and each type has a drag handle because the order is the order the documents box lists them in. "Retired (1)" is unfolded to show Hot work permit with Restore. At the foot, "Add a type" is a field with Add, so there is no box. |
| `png/types-editing` | Rigging tapped: its row turns into its own name field with Save, a line saying the new name shows on documents already held, and Retire and Cancel. Above that, Confined space has just been retired, so a line says "Retired Confined space. It stays on documents already held." with Undo, and Retired now reads (2). Nothing asked for confirmation. |
| `png/types-empty` | No types yet: a line says what types are for and suggests First aid or Working at height. The Add field is right under it. |
| `png/types-member` | The same list for someone without the documents right: no handles, no taps, no Add or Restore, and a line saying who can change the list. |
| `png/job-required-planner` | The planner's job panel for Install, Bay 4. "Required documents" shows Every seat (First aid, Working at height) and Rigger (Rigging, on top). Lead and Labourer share one row that reads "nothing more". Below, the seat chips read ✓ valid, × not valid and ! expires during job, judged on Mon 14 Dec to Fri 18 Dec, and the stat tiles use the same words. |
| `png/job-required-editing` | "Set required documents" opens a box with Every seat's chips, then Rigger's, each picked chip ticked and filled. "Lead, Labourer · nothing more" is folded, and unfolding it gives their chips. Save replaces the job's whole set and never stops anyone being assigned. |
| `png/job-required-empty` | A job with nothing required: a line says every seat reads valid until types are set, and "Set required documents" becomes the main button. |

## Stand-ins

- **The tick on a picked chip**: Blocks v2.2 marks a picked chip by its fill only. The design types the ✓ into the label, with a marked note in the box. Filed as [blocks#771](https://github.com/jirathip-dev/blocks/issues/771). Once it lands, impl drops the typed ✓.
- **✓ ! × on status badges**: Blocks v2.2 tells badges apart by colour only, though toasts already get these glyphs. The design types the glyph into the badge text, with a marked note under the seats. Filed as [blocks#772](https://github.com/jirathip-dev/blocks/issues/772). Once it lands, impl drops the typed glyphs. The fix covers every badge, so the documents popover and the crew chips get the glyphs too.
- **The Undo line**: drawn as a card with an Undo button because a still image cannot fire an action. Blocks already has this as an answer's toast with `undo`, shown for 8 s. Impl should return `type-retire`'s answer with `toast: { title, undo: { label: "Undo", action: "type-restore", values: { key } } }`, not draw a card.

## blocks check

`blocks check --all` on the seven screens in `screens/` (a scratch `.blocks/guard.json` pointing at them): **7 screens checked: 0 new errors, 0 known, 0 ignored, 0 warnings. PASS.**

## Notes for impl

- **Rename in place**: a row's tap sets the local state key `editing` to the type's key. The row hides, and its edit card shows (`show: { eq: [{get: "editing"}, key] }`). Each edit field is named `name_<key>`, so the forms don't share one state key. Save sends `type-save` with `key` and that field, and Cancel sets `editing` back to null.
- **Add** sends `type-save` with only `name`. The key is made from the name, and the type goes to the end of the list.
- **Retire** sends `type-retire` with no confirm, and the answer carries the Undo toast described above. Restore, in the Retired fold, sends `type-restore`.
- **Folded seat titles**: in the panel, titles with nothing on top share one row, "<titles> · nothing more". In the box they sit in one folded card. Unfolding it shows their chips, and picking one moves that title into its own group the next time the box opens.
- **A retired type a job still requires** shows in the box as a picked chip named "<name> (retired)", so it can be unticked. It is never offered again once unticked.
- **One set of status words**: the documents popover (`web/src/documents.ts`) badges a held document with "expires before job", "expired" or "missing". These become **not valid** (×), with the reason kept in the subtitle, e.g. "expired Fri 4 Dec" or "none held". "expires during job" (!) and "valid" (✓) stay as they are. The stat tiles read "seats not valid" and "seats that expire during job".
- **One date format**: every date reads `Mon 14 Dec`, and a span reads `Mon 14 Dec to Fri 18 Dec`. The year is added only when the date is outside the current year (`Mon 14 Dec 2027`). This replaces `date()`'s `14 Dec 2026` in `documents.ts`.

## How it is made

- `screens.mjs` builds each screen as Blocks data, and `build.mjs` writes `screens/<screen>.<state>.json` and the PNGs through Blocks' shot tool. To redraw: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/document-types/build.mjs`. The `types-owner` shots tap `retired` open first.
- It is drawn with Blocks **v2.2**, the version openworks pins, using only Blocks kinds. The only CSS is `../default-screens/openworks.css`.

## Renders

`328-document-types/` at 13f22a6
