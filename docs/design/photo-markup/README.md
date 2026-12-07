## Summary

Decision: any photo (daily report, inspection or attachment) opens one photo screen with a clear "← back" link and the tools Arrow, Circle and Note as 44 px icon and word buttons, plus Undo and a Delete that stays grey until you pick one of your own marks (a note asks first). Each mark saves the moment it is drawn, with its author's name on it and in the list; there is no Done to lose and no Clear all. A signed inspection shows marks read only. The after camera fills a phone's screen with a big shutter at thumb reach and the before laid faintly over the live picture; before and after then show side by side. Thumbnails show each photo's mark count, and the PDFs print the marks.
Screens: the marking screen; its states (no marks yet, saving, offline or save failed); the full-screen after camera; a signed inspection's after photo with before and after side by side; the daily report's photos with mark counts. Each at 1440 and 390.
Open questions: none. The icon and word tool buttons, the confirm on deleting a note, the camera and the thumbnail badges are marked stand-ins until Blocks has them (blocks#773, #774, #765, #775).

## Images

| Image | Decision it shows |
|---|---|
| `markup-report-photo-1440.png`, `markup-report-photo-390.png` | The shared photo screen, opened from photo 3 of a daily report. **← Daily report** at the top, then the job, the day and who took the photo. The marks toolbar (Blocks' own) sits on the photo; a marked stand-in line says what it becomes: **↗ Arrow · ◯ Circle · ✎ Note**, 44 px tall, the picked one pressed, Delete grey until one of your marks is picked, a note's delete asking first. **↶ Undo my last mark** sits under the photo. A toast says "Note saved. Everyone on this report sees it with your name" with its own Undo. Every mark names its author: notes end with the name, and "Marks on this photo (4)" lists each mark with its author, time and whether it is yours (solid, movable) or someone else's (dashed, read only). The footer says there is no Done and nothing to lose by going back. "Before and after" holds **📷 Take after photo**. |
| `photo-states-1440.png`, `photo-states-390.png` | The same screen in its other states. **No marks yet:** the tools, a hint to pick one and drag, Undo greyed. **Saving:** the new arrow shows at once with a "Saving arrow…" line. **Offline or save failed:** the mark stays on the photo and on the phone, a red line says "1 mark not saved yet. Kept on this phone" with **Retry now**; it is sent again by itself when the connection is back, and leaving the screen never drops it. |
| `after-camera-390.png`, `after-camera-1440.png` | The after camera, opened only by Take after photo. On a phone it fills the screen: the live picture with the before over it, a **×** to close at top left, "before at 40%" at top right, a small before thumbnail and one large round **shutter** at the bottom centre, within thumb reach. The real Blocks slider "Before photo shows at" (0 to 100%, steps of 5, 40% to start) sits above the picture. **Camera blocked? Pick a photo instead** opens the phone's own picker; with the camera permission refused it opens straight away. The shot saves as this photo's after, with no form. **Stand-in** (blocks#765, now also asking for the full-screen phone layout and shutter): the live camera is a still picture inside a dashed red edge. |
| `pair-inspection-photo-1440.png`, `pair-inspection-photo-390.png` | A signed inspection's after photo. A line says who signed it and when, and that marks are read only: no tools, no Undo, no Delete, every mark dashed (your own too). **Before and after** shows the two photos **side by side**, each with its date, its author and a mark count badge; tapping one opens it. **Stand-in** (blocks#775): Blocks' image strip does not yet draw captions or badges, so the pair is one marked picture. |
| `report-photos-1440.png`, `report-photos-390.png` | The daily report's photo strip: each thumbnail carries a **✎ N** mark count badge (none when unmarked) and "has after" when it has one. **Download PDF (photos with marks)**: the report and inspection PDFs print each photo with its marks drawn on it, each note ending with its author's name, and a key of who marked what. **Stand-in** (blocks#775): the badges. |

## Decisions for impl

- **One component, one screen.** Every photo opens the same Blocks `media` with `tools: ["arrow", "ellipse", "text"]` and its `draw`, `move`, `stretch` and `remove` gestures. Once blocks#773 lands, the tools are sent with the labels Arrow, Circle and Note and their icons. Nothing about marks is drawn in page code.
- **Back link.** The first block is a plain button "← <where it came from>" (Daily report, Inspection item N, the attachment's record).
- **Marks are data, per photo and per author.** A mark is a row beside the photo (photo id, author, kind, `at`, `to`, text, made at) in Blocks' 0 to 1 places. Each draw, move or delete is saved at once. There is no Done or Save, so cancelling or going back never loses a mark, and there is no Clear all.
- **Every mark has an author.** The server always sets the author from the signed-in user, never from the client. A note's text is shown with " (First name)" added, and the list has one row per mark naming its author.
- **Undo.** "Undo my last mark" undoes your own last draw, move or delete on this photo in this visit, as a normal saved change. It is grey with nothing to undo. Each save's toast also offers Undo.
- **Delete.** Blocks already greys Delete until one of your marks is picked. Deleting a note asks "Delete this note?" first (blocks#774); deleting an arrow or circle is one tap and can be undone.
- **Saving and offline.** A mark draws at once and shows "Saving…" until the server confirms. If it can't be saved, it is kept on the device in a queue, shown with a "not saved yet" line and Retry now, and sent again when the connection is back.
- **Who sees and who edits.** Whoever can see the photo sees all its marks. Other people's marks are `fixed: true` with `group` set to the author's name (dashed, named to a screen reader). Only the author moves or deletes a mark. On a signed inspection the media is sent with no tools or gestures, so every mark is read only.
- **Author colour.** You are `accent` (purple). Other authors take `info` (teal), then `ok`, then `warn`, in the order they first marked the photo. `bad` (red) is never an author colour.
- **Before and after.** A photo has at most one after. The saved shot becomes a new photo in the same place, linked as the before's after. Retake (on an open record) replaces the after, and the old one stays in the history. The pair shows side by side.
- **The camera.** Back camera, full screen on a phone, the before over the live picture at the slider's opacity (40% to start, not remembered), and a large shutter at the bottom. With the permission refused or no camera, the platform picker opens (`upload` with `capture`) and the picked file saves as the after.
- **Thumbnails and PDF.** Thumbnails carry a mark count. The daily report and inspection PDFs draw each photo's marks over it in the author's colour, with each note's author and a key of authors under the photo.

## Stand-ins

- Tool buttons with an icon and the app's own word, 44 px, pressed when picked: [blocks#773](drover://blocks/issues/773). Drawn as Blocks' current toolbar, with a "STAND-IN" line above it.
- A confirm before deleting a note: [blocks#774](drover://blocks/issues/774). Described on the same STAND-IN line.
- The camera with a faint overlay, full screen on a phone with a thumb-reach shutter: [blocks#765](drover://blocks/issues/765) (extended after this review). In `after-camera-*.png` it is a still picture with a dashed red edge and a "STAND-IN" label.
- An image strip with captions and count badges: [blocks#775](drover://blocks/issues/775). In `pair-inspection-photo-*.png` and `report-photos-*.png` it is one picture with a dashed red edge and a "STAND-IN" label. (Blocks' screenshot tool also can't load fixture pictures into `images`, blocks#671.)

## Checks

- `blocks check --all` can't run: this repo has no `.blocks/guard.json` yet (#311 adds it).
- Blocks' harness in check mode (`web/shot/cli.ts --check`) ran on all five screens at 1440 and 390: exit 0 each, with nothing reported.
- Drawn with Blocks **v2.2**, the version openworks pins. To redraw: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/photo-markup/build.mjs`. `screens.mjs` holds the screen data, and the `.json` files are its output.

## Renders

`310-photo-markup/` at 011fb18
