# Design recipe

Every design lane reads this.

## Medium

- HTML mockups drawn with Blocks at the version `web/package.json` pins, in `docs/design/<slug>/`.
- PNGs at 1440 and 390, light and dark.
- A README mapping each image to the decision it shows.

## Short copy, table layouts

- No sentence that explains a rule of the system: what a tap changes or never changes, where a value comes from, what is or is not paid. The behaviour goes in the README for impl, not on screen.
- Help is at most one short line per section. An empty state is one short line ("No one yet.").
- Status is a short chip ("12d left", "Expired", "Missing", ✓ ⚠ ✕) or a count ("5/7", "N selected"), never a sentence.
- Lists are checklists or tables grouped with a count in the header ("Rigger 5 · 40 h"), not one card per field. One compact count line replaces a row of stat cards.
- Meta under a row is one short grey line ("Ana Silva · 7 Dec").
- When the system openworks replaces has the same screen, start from its layout and say in the README where the design differs and why.
