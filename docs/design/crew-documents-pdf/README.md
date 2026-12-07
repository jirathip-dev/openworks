## Summary

Decision: the job panel's crew seats list ends with a "Crew documents PDF" button and one line saying who is missing what, so you know before you send it. The PDF opens with a cover under the letterhead: the job, client, site, days, crew and when it was made, then a table of the crew with each person's documents status (the same valid / expires during job / not valid as the seat chips), why, and their page. Each person then gets a divider page: their name, seat, status, and each required document with its status, file, expiry and page. A missing one reads "Missing: no document on file", and no blank page is added for it. Their documents' current versions follow: photos as pages, PDFs as they are. Bookmarks: Cover, then each person, with their documents under them.
Screens: the job panel with the button, the cover page, and the divider of a person with a missing document, each at 1440 and 390.
Open questions: none. Only documents the seat requires go in, not the person's other documents. A missing document gets no bookmark, since it has no page.

## Images

| Image (at `-1440` and `-390`) | Decision it shows |
|---|---|
| `png/assign-crew-1440.png`, `png/assign-crew-390.png` | The planner's job panel for Install, Bay 4. Under "Crew A · seats" (the seat chips from #307) sits the "Crew documents PDF" button (a plain button, not the primary one; Edit job stays primary). Under it, one line: "One file for the client: a cover, then each person's divider and documents. Ben Okafor has no Rigging; the PDF says so." With no seats the section, and so the button, is not drawn. The button needs only the documents read right. It never blocks on a missing or expired document. |
| `png/pdf-cover-1440.png`, `png/pdf-cover-390.png` | Page 1, the cover. The letterhead heads it, as the shared pipeline (#329) draws every PDF. Then "Crew documents" with the job and project; Client, Site, Days, Crew (4 people) and Made (when and by whom). Then the Crew table: Name, Seat, Documents (the chip's word and colour), Note (what fails, e.g. "Working at height expires Fri 11 Dec; Rigging missing") and Page (where the person's divider is). A closing line says documents are judged on the job's days and how many are missing. On the right, the PDF's bookmarks. |
| `png/pdf-divider-1440.png`, `png/pdf-divider-390.png` | Page 6, Ben Okafor's divider. The letterhead, his name, then "Rigger · Install, Bay 4 · Mon 14 Dec to Fri 18 Dec 2026"; "Documents for this seat" with his chip (not valid). Each required type in the seat's order: First aid (valid, file, expiry, p. 7), Working at height (expires before job, p. 8) and Rigging, shown in red as "missing" with "Missing: no document on file. Not in this PDF." and no page. A last line says the pages after it are each document's current version in this order. |

## The PDF, page by page

1. The cover (1 page).
2. For each seated person, in the seats' order: a divider (1 page), then each required document that has a current version, in the seat's order of required types. An image (jpg, png) is placed as one page, fitted inside the margins. A PDF is appended page for page as it is, with no letterhead stamped on it.
3. Bookmarks: "Cover"; then one per person, "Ana Silva", pointing at their divider; under it one per document, "First aid", pointing at its first page. A missing document has no bookmark; its divider line names it.
4. The cover and dividers carry the letterhead. The documents' own pages do not.
5. The file is named after the job and the day it was made, e.g. `crew-documents-install-bay-4-2026-12-08.pdf`. It opens or downloads as the job order PDF does.

## Notes for impl

- Status words and colours are the seat chips' (`web/src/documents.ts`: valid, expires during job, not valid) and each document's (valid, expires during job, expires before job, expired, missing), judged on the job's days as #307 does. The PDF does not judge documents in a new way.
- The pages are drawn here with Blocks so the owner can approve their content and order. The real cover and divider are a typst print template on the shared pipeline: an A4 page with the same parts in the same order. The Blocks table's filter, sort and columns tools and the "Page N of M" header line belong to the drawing, not the print. The "Bookmarks" side list stands for the PDF reader's outline.
- Page numbers in the cover table and on the divider are the printed PDF's pages, counted after each appended PDF's own pages.

## How it is made

- `screens.mjs` builds the three screens as Blocks data over fixed sample data; `build.mjs` writes them to `screens/` and draws each with Blocks' headless harness at 1440 and 390, using `../default-screens/openworks.css`.
- Only Blocks kinds are used (sidebar, section, list and row with `indent` for the bookmark tree, table with `tone` cells, hero for the page titles, text, button). No stand-ins.
- Drawn with Blocks **v2.2**, the version openworks pins. To redraw: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/crew-documents-pdf/build.mjs`.

## blocks check

`blocks check --all` on the three screens in `screens/` (run with a scratch `.blocks/guard.json` that names that folder): `3 screens checked: 0 new errors, 0 known, 0 ignored, 0 warnings. PASS`.

## Renders

`350-crew-documents-pdf/` at e49cbf1
