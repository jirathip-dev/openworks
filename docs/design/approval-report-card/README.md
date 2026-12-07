## Summary

Decision: a daily report waiting for approval stops being a list of label/value rows. Its card shows people and hours as two figures at the top, then "Work done" as readable text, then "Issues" in amber, then the report's photos as thumbnails; tapping a photo opens it full size, and you can step through the rest. A report with no issues and no photos simply has no Issues or photo part. Job orders keep their fact rows for now and can use the same parts later.
Screens: the Approvals inbox with a full report, with a report that has no issues or photos, and with a photo opened full size; each at 1440 and 390.
Open questions: none. The amber colour of "Issues" is a marked stand-in until Blocks draws a text's tone (blocks#763).

## What each image shows

All images are in `png/`.

| Image | Decision it shows |
|---|---|
| `approvals-filled-1440.png`, `approvals-filled-390.png` | The report card (Install, Bay 4): a Blocks `stat` with two tiles, 3 people and 22.5 hours, at the top. Then "Work done" as a `text` block, then "Issues" as a `text` block with `tone: "warn"`, then an `images` strip (`size: "small"`) of the report's three photos, then Approve and Return. On a phone the strip scrolls sideways. The job order below keeps its fact rows. |
| `approvals-quiet-1440.png`, `approvals-quiet-390.png` | A report with no issues and no photos (Site survey): only the stat and "Work done" are drawn. No empty "Issues" or "Photos" heading, no "0". |
| `approvals-photo-1440.png`, `approvals-photo-390.png` | Tapping a thumbnail opens Blocks' own image viewer over the inbox: the photo at full size, "1 / 3" with previous and next, save and close. A swipe or the arrow keys step through the photos, and pinch or double tap zooms. |

## The card's blocks

For each waiting daily report, in this order:

1. `stat`, id `<id>-crew`: items `people` (head count) and `hours` (person-hours, recorded only). The tile has no unit, because Blocks puts a unit on its own line under the figure.
2. `text`, id `<id>-done`: `**Work done**`, then the report's work-done text.
3. `text`, id `<id>-issues`, `tone: "warn"`: `**Issues**`, then the report's delays and issues. Left out when the report has none.
4. `images`, id `<id>-photos`, `size: "small"`: one item per photo (`src`, `alt`). Left out when the report has no photos.

The card keeps `kind: "ask"`, its title, its subtitle (who and which day), and Approve and Return. Other approval kinds (job orders, packs' cards) can use the same `stat`, `text` and `images` blocks in their card. The tests can read this order on the card's block tree.

## Stand-ins

- Toned text: Blocks' `text` has `tone` in its schema, but its renderer ignores it. `standin.css` colours the Issues text amber and draws a dashed outline with a "stand-in: text tone" tag, so it shows in every image. Filed as blocks#763; the screen waits for it. A warn-toned card nested inside the report card was tried and rejected: inside a card Blocks removes the inner card's padding, so its amber edge sits on the text.

## Blocks check

- `blocks check --all` on the three screens (`screens/*.json`, Blocks v2.2): `3 screens checked: 0 new errors, 0 known, 0 ignored, 0 warnings. PASS`.
- `blocks check --all --render` finds 30 errors, none of them on the new stat, text or photo blocks. 27 are render/tap-target (the Approve and Return buttons, the filter chips, the sidebar) and 3 are render/contrast (the "returned" badge in Decided). The current approvals screen (`default-screens/screens/approvals.filled.json`) gets the same kinds of findings on the same parts under the same check, so this design adds none.

## How it is made

- `screens.mjs` builds the three screens as Blocks screen data, written to `screens/`. `photos.mjs` draws three sample site photos (drawings, not real photos) into `photos/`.
- `build.mjs` uses the openworks look from `../default-screens/look.mjs` and `layout.css`, writes `openworks.css` with Blocks' `css`, and draws each screen with Blocks' headless harness (`web/shot/cli.ts`, WebKit) into `png/`.
- These two files only make the renders work and are not part of the design. The harness serves nothing but its own files, so the photos are passed to it as extra files and their `src` points at those (`css/2`…). `main.js` wraps the page in a `<main>`, as the app's Blocks shell does, because Blocks' viewer only collects photos inside `<main>`.
- To redraw: `BLOCKS=<a Blocks v2.2 checkout with web/node_modules> node docs/design/approval-report-card/build.mjs`.

## Renders

`331-approval-report-card/` at 1f7bbae
