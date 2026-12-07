## Summary

Decision: each seat's documents are judged against the job's dates, not today. A seat's chip is green "valid" when every required document runs past the job's last day, amber "expires during job" when one runs out between the start and the end (naming that day), and red "not valid" when one is missing or expires before the job starts. A job with no end date is judged on its start date. Tapping the chip opens the person's documents in a box over the screen (a bottom sheet on a phone). It shows the job's dates it checked against, in the company's time zone. The seat's required types come first, each with View plus Replace or Upload, then "Other documents (N)" with View only. Each document can unfold "Earlier versions (N)", showing who replaced it and when, with View.
Screens: the popover for a seat that is not valid, one that expires during the job, and one that is valid (as an Owner and as a Member), plus Earlier versions opened. Each is drawn at 1440 and 390.
Open questions: none. Blocks has no anchored popover for content, only for menus, so the "popover" is Blocks' modal.

## Images

| Image (at `-1440` and `-390`) | Decision it shows |
|---|---|
| `png/popover-not-valid-owner` | Ben Okafor's red "not valid" chip opened by an Owner or Manager. The top line names what fails ("Working at height expires Fri 11 Dec, before the job starts; Rigging missing") and the job's days it was checked against, Mon 14 Dec to Fri 18 Dec 2026, UTC+07:00. Required types come first: First aid (valid: View, Replace), Working at height (red "expires before job", Replace as the main button), Rigging (missing: Upload as the main button). Then "Other documents (2)": Forklift licence and Driving licence, View only. Earlier versions are folded. |
| `png/popover-expiring-owner` | Lena Kovac's amber "expires during job" chip. The top line reads "Expires during the job: First aid on Wed 16 Dec". In the required list First aid carries the amber tag and "expires Wed 16 Dec, during the job". Working at height runs past the job's end, so it is valid. Amber does not count toward "seats not valid". It has its own figure, "expire during a job". |
| `png/popover-valid-owner` | Ana Silva's "valid" chip: both required types valid, each with View and Replace; one other document. |
| `png/popover-valid-member` | The same seat seen by a Member without the documents right: View only, no Replace or Upload. A missing type would read "No document yet. Someone with the documents right can upload it." |
| `png/earlier-versions-owner` | "Earlier versions (2)" opened under Working at height: newest first, each titled "Replaced by Ana Silva, 2 Dec 2024", then its file, the day it was added and its expiry, and View. Read only: no restore and no delete. The current document's View and Replace sit above the fold, so they never read as an old version's. |

The screen behind each popover is the planner's job panel for Install, Bay 4. Its "Crew A · seats" list shows each person with their seat title and the chip. The job panel lists the job's days. The planner's top figures gain "seats not valid" (red) and "expire during a job" (amber). The chip informs and never blocks assigning anyone (ADR decision 8).

## How it is made

- `screens.mjs` builds each screen as Blocks data, in the shape of the ADR's web types (`Held`, `Needed`, `SeatDocuments`, `EarlierVersion`) and its three actions: `document-view` (a document), `document-replace` (a document) and `document-upload` (a worker and a type). `screens/` holds the result, `<screen>.<state>.json`, for impl's builder tests.
- Only Blocks kinds are used. The chip is a row's `badge` whose `tap.sheet` opens the modal. Each document is a `card` (`badge` for its standing, `subtitle` for its file and dates, `buttons` for View, Replace and Upload). "Earlier versions (N)" is a card with `fold`, holding one card per version. There are no stand-ins and no app CSS beyond `../default-screens/openworks.css` (the openworks pair and style).
- Drawn with Blocks **v2.2**, the version openworks pins (`@jirathip-dev/blocks` 2.2.0). Two newer Blocks features are not used: a section's `fold` and the web drawing of a row's `button`. Both exist on Blocks' staging but not in 2.2.
- To redraw: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/worker-documents/build.mjs`. The `earlier-versions` shot taps `earlier-d33` open first.

## blocks check

`blocks check --all` on the five screens in `screens/`: **0 errors, 2 warnings, PASS.** Both warnings are `lint/actions-many` (13 actions, the limit is 12) on `popover-not-valid` and `earlier-versions`. They come from counting the popover's own View, Replace and Upload buttons against the screen behind it. In the app the popover is built on its own (`popover(seat)`), so the job panel stays well under the limit.

## Notes for impl

- The fold line of a v2.2 card is plain text with no chevron. Once openworks moves to a Blocks release with a section `fold`, "Earlier versions (N)" can become one with no change in what it shows.
- Judging, per required type, with the expiry day as the first day the document is not valid (ADR): none is missing; an expiry on or before the job's start is red "expires before job" (or "expired" once that day has passed); an expiry after the start and on or before the end is amber "expires during job"; otherwise it is valid. A job with no end date uses its start as its end. A seat's chip takes the worst of its required types. `judge` in `screens.mjs` is this rule.
- Dates read "added 2 Dec 2024 · expires 10 Mar 2029", "expires Wed 16 Dec, during the job" or "expires Fri 11 Dec, before the job starts".
- In Blocks v2.2 a card subtitle's tone draws no colour, so the badge alone carries red or amber.
- Setting a company's document types and a job's required types has no screen here; it is the follow-up the amendment files.

## Renders

`307-worker-documents/` at b51103a
