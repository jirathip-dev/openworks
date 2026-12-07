## Summary

Decision: a site lead asks for people on one phone screen: a job, a run of days (any day can be dropped), and the lines as one table (position, how many, hours a day, who), with the pack's ticket mark as a tag column on each line. Under the lines, "Becomes" is one figure: seats, days and hours. The lead's note to the approver is shown as a quote. The approver sees the same table, figure and quote on one card in Approvals, with Approve and Decline, and the request keeps its own rail link.
Screens: the manpower request (new, draft, a line being edited, waiting, declined, approved) and Approvals with the request card (waiting, and refused because a named person is already seated), each at 1440 and 390.
Open questions: none.

## How it is made

- `screens.mjs` builds each state as Blocks screen data (written to `screens/<screen>.<state>.json`); `build.mjs` draws them with Blocks v2.1 (v2.1-138)'s headless harness (WebKit) on the openworks look and layout of `../default-screens` (`look.mjs`, `layout.css`, the same as `web/src/theme.ts`). It writes no CSS of its own and has no stand-ins.
- To redraw: `BLOCKS=<a blocks v2.1-138 or later checkout with web/node_modules> node docs/design/manpower-request/build.mjs`.
- `blocks check`: could not run. The repo has no `.blocks/guard.json` (`blocks: .blocks/guard.json: not found` on every screen). Blocks' own look gate (`gated`) passed, and every screen rendered without error.
- Impl note: a form inside a Blocks `sheet` puts its fields in one row and clips them at both widths. So a tapped line opens in place as a labelled form (`request-line`), not in a sheet.
- The lines are a Blocks `table` (on a phone each line folds to a row: position, the ticket tag, how many, then hours and who). The figure is a `stat`, and the note is a `text` quote. Blocks always draws a table's row count, sort and columns bar. Filter is off, and no column sorts.
- Revision (q5572): lines as a table with the ticket tag column, "Becomes" as a stat, the note as a quote, the ticket toggle inside the line's form. Decline and the rail link stay.

## Images (`png/`, each at `-1440` and `-390`)

| Image | Decision it shows |
|---|---|
| `request-new` | A new request starts empty: pick a job, a first and last day, then add lines. "My requests" sits beside it on wide screens and below it on a phone. Save draft is in the title bar. |
| `request-draft` | The days of the run show as chips, and a tap leaves a day out (Wed 16 is out). The lines are one table: Position, How many, h/day, Who, and the pack's Ticket tag on the lines that need one. Under it, "Becomes 5 seats · 3 days · 108 h", and a line that says nothing is on the plan before approval. The buttons are Send for approval and Discard draft, which asks first. The steps read Draft, Waiting, Decided. |
| `request-line` | Tapping a line opens it in place above the table, with labelled fields: Position (from titles already in use), How many, Hours a day, Person ("Anyone" or a worker), and the pack's "Ticket needed" toggle. Naming a person makes How many 1. Then Done and Remove this line. The total stays under the lines. |
| `request-waiting` | Once sent, it says who it went to and that a change sends it again. It stays editable, with Save and send again and a Withdraw that asks first and says the plan does not change. |
| `request-declined` | The approver's note is a quote at the top, signed with their name and the day. The line they questioned shows its count as a warning tag ("3 → ask 2"). The lead edits it and taps Send again. There is no Withdraw from declined, as in the ADR's statechart. |
| `request-approved` | Read only: who approved it and when, the same table with a Became column ("3 open seats", "1 seat, filled"), "Became 5 seats · 3 days · 108 h" and the lead's note as a quote. It says an approved request does not change, and offers "New request for this job". |
| `approvals-filled` | The request is one ask card beside reports and orders. Its title is the job, and its subtitle is the lead and the exact days. Inside: the lines table with the ticket tags, the "Becomes" figure and the lead's note as a quote, then Approve and Decline. A chip filters to Requests. Decided requests are listed with their outcome. |
| `approvals-refused` | A yes the seat rule refuses (a named person already holds a seat on that job and day) changes nothing. The card names the line, the person and the day, and says what to do next. |

The screens hold no money, no trade and no customer. Positions (Helper, Lead hand, Driver, Inspector) are sample seat titles, and "Example pack" stands in for any pack.

## Renders

`305-manpower-request/` at 6b0a5ac
