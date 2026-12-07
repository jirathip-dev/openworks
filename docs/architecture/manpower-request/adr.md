# ADR: a manpower request is approved into seats

## Summary

Decision: A manpower request is its own record: a job, its days, and lines of position, head count and hours, each open to anyone or naming one worker. It has five states and is decided in the one approvals inbox. A yes makes the seats in the same step: one new seat per head on the request's days, open unless the line names a worker, each seat remembering its line. Before a yes, and after a no or a withdraw, the plan is untouched. Hours stay on the request line. An approved request is final.
Slices: one PR, four commits, each green: (1) the tables, queries and the state rule; (2) the request's routes with edit-reopens, withdraw and a pack's line fields; (3) approval into seats through the planner's own seat rule; (4) the phone screen and the approval card, once the design is approved.
Open questions: two. (1) #133 and #143 say the core has no approval kind of its own and list manpower as a pack's right; this issue makes the request the core's one kind with a core right "approve manpower", so its build waits for #143. My default is yes to both. (2) An approved request cannot be edited: a change is a new request, or the planner edits the seats. My default is yes; the other way needs seats to be removed, which the core cannot do today.

## Question

A site lead asks for people for a job and day. An approver decides. Only then does the plan change. Where does the request live, who moves its state, and how does a yes become seats without a second way to decide or a second way to write a seat?

What the code gives today:

- A seat is a job, a title, an optional worker and a set of days (`works.seats`, `works.seat_days`). It holds no hours and cannot be deleted. The board already counts a seat with no worker as an open seat, and Today shows it to planners.
- The approval engine keeps one row per ask, with one live row per kind and subject. `decide` writes the decision and nothing else; a job order's approval changes nothing in the job order.
- A hook sees a change's name and body and gets no transaction, so it cannot write rows beside the change.
- A write leaves one audit row and one event, written by the router.

## Options and decisions

| # | Question | Options | Decision |
|---|---|---|---|
| 1 | Who decides, and where are seats made? | (a) The request has its own approve and decline routes. (b) A hook reacts to the approval's event. (c) The engine's `decide` calls the request's rule in its own transaction. | (c). With (a) there are two ways to decide and the engine's rules (the right, never your own, a note on a no, an assistant only proposes) are written twice. With (b) the seats cannot be in the same commit. |
| 2 | Where does the state live? | (a) Derived from the approval row. (b) A status on the request, moved together with the approval row. | (b). Draft and withdrawn have no approval row to derive from. One function moves both, in one transaction, and the pairing is a table in [`shapes.md`](shapes.md). |
| 3 | What does a line become? | (a) New seats, one per head. (b) Fill or stretch seats of the same title the job already has. | (a). It is what the AC says, it needs no guess about which seat was meant, and each seat can name its line. |
| 4 | Where do the hours go? | (a) They stay on the line; a link row ties each seat to its line. (b) A new hours column on a seat's day. | (a). The planner plans heads today, not hours; (b) changes the seats' routes, the board and the exports for something this issue does not ask. The link is needed anyway to trace a seat. |
| 5 | What can be edited? | (a) Draft, submitted and declined; approved and withdrawn are final. (b) Approved too, reopening it and planning its seats again. | (a). (b) must remove or rewrite seats the planner may have filled since, and the core has no seat removal. Open question 2. |
| 6 | How is a run of days stored? | (a) Every day, as rows. (b) A first and last day, opened by the job's calendar. | (a). It is how a seat's days are stored, the approver decides exactly the days shown, and the core has no weekday arithmetic to open a range with. The phone turns a run into days. |
| 7 | What is "back to waiting for approval"? | (a) Keep the pending approval row and change it. (b) Close it and ask a new one. | (b). The approver's open card holds the old id, so a yes on what they no longer see finds nothing and refuses. No version number is needed. |

## Decision

1. **The record.** `works.manpower_requests` (job, status, note, who asked), `works.manpower_request_days`, `works.manpower_request_lines` (position, heads, hours, optional worker) and `works.manpower_request_seats` (line to seat). A line that names a worker has one head, held by a check in the table.
2. **The states.** Draft, submitted, approved, declined, withdrawn, with the moves of the statechart in [`shapes.md`](shapes.md) as one function in the core. Saving a submitted or declined request leaves it submitted with a new pending approval. Approved and withdrawn do not change.
3. **The approval.** The request is the approval kind `manpower_request`. `submit` asks it, an edit closes and asks again, `withdraw` closes it. It is decided only through `/approvals/decide`; the generic `/approvals/request` and `/approvals/reset` refuse this kind, so the pairing cannot be broken from outside.
4. **Its right.** The kind names its own right. After #133 and #143 that is the core right "approve manpower", checked on the job's project, never by the asker. On today's engine it is the one Approve word; the difference is one constant.
5. **A yes becomes seats.** In the decision's transaction: the request moves to approved, then for each line and each head `seats::add` adds a seat with the line's position, the line's worker or none, and the request's days, and a link row records it. The seat rule runs as for any seat: a named worker who already holds a seat of the job on one of the days refuses the whole decision, naming the line. So does a job that is finished or cancelled. A no only moves the request to declined.
6. **The approval is the authority to seat.** The approver needs the kind's right, not the right to plan the job.
7. **A pack's fields.** Lines are read as records of kind `manpower_request_lines`, so a pack's existing extension adds fields to each under `ext`. The pack saves its values by its own route, keyed by the line's id, which an edit keeps. The phone screen gets a `pack-request` slot.
8. **The trail.** `manpower.save`, `manpower.submit`, `manpower.withdraw`, `manpower.discard` and `approvals.decide` are declared writes, so the router leaves each its audit row and event. A pack's `before_commit` can refuse any of them.

## Consequences

- Nothing in the planner changes and nothing there knows of requests. The approved heads appear as open seats on the board and in Today, where planners already look.
- Seats made by a request are ordinary seats from then on: the planner fills, renames or moves them, and the request does not follow. The link shows where a seat came from, not what it is now.
- A lead who asks day by day adds new seats each day. The run of days is the way to ask once; how the planner groups many seats of one position is #306's.
- The approval's seats leave one event, `approvals.decide`, not one per seat. Whatever #142 hangs on a seat being written must sit in `seats::add`, which this decision makes the one place a seat is added.
- A named line can be refused at approval although it passed when saved, because the plan moved in between. The message names the line; the lead edits it or the approver declines.
- Changing only a pack's field does not reopen the request, because it does not pass through `save`. A pack that wants its fields covered by the approval refuses the change in its own route once the request is not a draft.
- Hours on a request are asked hours. They are never copied to a daily report by this issue and never become pay; #306 reads them when it fills the report's crew.
- `areas/approvals.rs` is edited by both this issue and #143. Building this after #143 avoids the conflict and gives the kind its real right from the first commit.
- Limits checked at the edge: 1 to 31 days, 1 to 99 heads a line, hours above 0 and at most 24, no worker named twice, a position that is not empty.

## Hot files

`web/src/index.ts` and `web/src/mount.ts` are on the hotspots list and #166 converts them. This issue adds one new file, `web/src/request.ts`, and one line to each of the two, or one entry in #166's layout if that merged first. New Rust goes in new files of the collected folders; the frozen files are not touched. Server tests go in a new file, not in `tests/server.rs`.

## `.drover/arch.toml`

No lines: this issue converts no file.
