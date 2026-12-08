## Summary

Decision: the photo screen keeps only the back link, one meta line, the tools (Arrow, Circle, Note, Delete) and Undo. Every sentence about how saving works is gone. The marks list stays as one line per mark, "Arrow · Ana Silva", because arrows and circles carry no name on the photo. The empty photo shows no hint line (Blocks' "pick a tool, then drag on the photo" goes too). Toasts and states are short words ("Note saved", "Saving…", "1 not saved", "✓ Signed · Grace Lim · Thu 3 Dec"). Before and after keeps its layout with no help line. The after camera doesn't change.
Screens: the photo with marks; its states (no marks, saving, not saved, delete a note); a signed inspection's after photo with its before and after. Each at 1440 and 390, light and dark.
Open questions: none.

## Images

| Image | Decision it shows |
|---|---|
| `photo-light-1440.png`, `photo-light-390.png`, `photo-dark-1440.png`, `photo-dark-390.png` | The photo screen. **← Daily report**, then one grey line "Install, Bay 4 · Tue 1 Dec · Ben Okafor 10:42". Blocks' toolbar on the photo (tools, and Delete on the right). Caption "column-c3.jpg · 4 marks" (the "the photo itself is never changed" part is gone). **↶ Undo** (was "Undo my last mark"). Toast **Note saved** with Undo (was "… Everyone who can see this photo sees it with your name."). **Marks · 4**: one line per mark, "Circle · Ben Okafor", with no time, "(you)", "solid, yours to move or delete" or name badge, and no footer (the "Each mark saves the moment you draw it: there is no Done…" line is gone). **Before and after** holds only **📷 Take after photo**, with no footer. |
| `photo-states-light-1440.png`, `photo-states-light-390.png`, `photo-states-dark-1440.png`, `photo-states-dark-390.png` | The states, each headed by its name. **No marks:** the photo with its tools and the caption "column-c3.jpg", and no hint line under it (the owner's revise: Blocks' "pick a tool, then drag on the photo" and the app's "Pick Arrow, Circle or Note, then drag…" both go). Undo is grey. **Saving:** the mark shows at once, with the toast "Saving…" (was "Saving arrow…"). **Not saved:** the toast "1 not saved" in red with **Retry** (was "Offline: 1 mark not saved yet. Kept on this phone." and "Retry now"). **Delete a note:** "Delete this note?" with the note's text, then **Delete** and **Keep** (was "… goes for everyone who sees this photo", "Delete note", "Keep it"). |
| `signed-pair-light-1440.png`, `signed-pair-light-390.png`, `signed-pair-dark-1440.png`, `signed-pair-dark-390.png` | A signed inspection's after photo. **← Inspection, item 4**, the meta line, then a grey status **✓ Signed · Grace Lim · Thu 3 Dec** (was "… Marks are read only: no tools, nothing to add or delete."). No tools and no Undo. **Marks · 2** in the same one-line rows (the "every mark is read only, your own too" footer is gone). **Before and after:** the two photos side by side, then a row for each (date · author, a ✎ N chip, tap to open), with no footer. |

The after camera isn't drawn because its layout and copy stay as they are: "← column-c3.jpg", the camera, and "Camera blocked? Pick a photo instead".

## Notes for impl

- Only copy and blocks that only explain go. Behaviour stays the same: saving each mark at once, Undo, the Delete rules, asking before a note is deleted, offline retry, read-only on signed, mark colours and the after camera.
- Copy: caption `<name> · N marks` (or just `<name>` with none); Undo `↶ Undo`; toasts `<Kind> saved` (Undo), `Saving…`, `N not saved` (Retry); signed `✓ Signed · <who> · <day>`; confirm `Delete this note?` with the note text, `Delete` and `Keep`.
- Marks list: header `Marks · N`, each row's title `<Kind> · <author>` only. The section has no footer, and Before and after has no footer in either state.
- No empty-photo hint: drop the app's own, and turn Blocks' off once blocks#779 lands (until then the app shows Blocks' line).
- The context line is the record, day and who took the photo, separated by " · ".

## Stand-ins

- Tool buttons with the app's own words (Arrow, Circle, Note): [blocks#773](drover://blocks/issues/773), filed for #310. Blocks still names them arrow, ellipse, text. A bold "STAND-IN blocks#773" line sits above the toolbar in `photo-*.png`.
- The before and after `images` strip: Blocks' screenshot harness can't load fixture pictures into `images` ([blocks#671](drover://blocks/issues/671)). In `signed-pair-*.png` it is one picture with a dashed red edge and a "STAND-IN" label. The app uses the real `images` block, as today.
- No hint under the empty photo: Blocks always draws "pick a tool, then drag on the photo" on a markup photo with no marks and has no way to turn it off: [blocks#779](drover://blocks/issues/779). `photo-states-*.png` is drawn with that line taken out of a scratch copy of Blocks v2.2, and a bold "STAND-IN blocks#779" line sits above the empty photo.
- Toast buttons (Undo, Retry): the headless harness draws toasts without their button, so they don't show in the images. The app draws them as it does today.

## Checks

- `blocks check --all` (Blocks 2.2) on the three screens, in a scratch repo with a `.blocks/guard.json` naming that folder, because openworks has none:
  - As drawn: `3 screens checked: 7 new errors … FAIL`. Every error is `lint/fault` on a fixture picture's `data:` URL.
  - With the pictures' `src` set to a file path, as the app sends them: `3 screens checked: 1 new errors … FAIL`. The one left is `lint/destructive-unconfirmed` on the "Delete this note?" card's Delete. That card is itself the confirm, a stand-in for a toolbar Delete that asks first (blocks#774), the same as the app today. Adding `confirm` would ask twice.
- Drawn with Blocks **v2.2**, the version openworks pins, with the empty-photo hint removed in a scratch copy (blocks#779). To redraw: `BLOCKS=<a blocks v2.2 checkout with web/node_modules> node docs/design/photo-markup-short/build.mjs`. `screens.mjs` holds the screen data, and the `.json` files are its output. The scene pictures come from `310-photo-markup/screens.mjs`.

## Renders

`377-photo-markup-short/` at f13d070
