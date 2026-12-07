# Statecharts

The lifecycle of each core record. W11 (#11) and W21 (#21) hold these as tests: every state and transition here, and no other.

## Project stage (by kind)

```mermaid
stateDiagram-v2
    [*] --> open
    open --> open: move to another open stage
    open --> won: win (opens and numbers its proposed jobs; each needs a planned window unless it is workshop work)
    open --> lost: lose (needs a reason; a note when the reason asks for one)
    lost --> open: reopen
    won --> done: every job is finished or cancelled
    done --> won: reopen a job
    won --> open: un-win (only while no job of it has a report, crew day or booking; the jobs go back to proposed)
```

## Job

```mermaid
stateDiagram-v2
    [*] --> proposed: its project is created (a lead can be scheduled before it is won)
    proposed --> proposed: reschedule
    proposed --> open: its project is won, or it is opened from the planner (it takes its number)
    open --> proposed: its project is un-won
    open --> open: reschedule, record actual dates
    open --> finished: finish (actual end set)
    finished --> open: reopen
    open --> cancelled: cancel (by hand, reports or not)
    cancelled --> open: uncancel
```

## Daily report

```mermaid
stateDiagram-v2
    [*] --> saved: save
    saved --> saved: edit (each save a kept version)
    saved --> deleted: delete (a kept version)
    deleted --> saved: restore (a kept version)
```

A report has one Save and stays editable at any age; a mistake is fixed by editing or by a rollback to a kept version.
A deleted report is left out of lists, sums and Today; it keeps its details and versions until it is restored.

## Approval, job order, booking

```mermaid
stateDiagram-v2
    [*] --> pending: request
    pending --> approved: decide yes (signature when the kind asks)
    pending --> rejected: decide no (note)
    rejected --> pending: request again
    approved --> none: reset (an Owner, by hand)
    none --> pending: request
```

A job order is `draft → issued → superseded`; issuing is the sign-off: it needs Plan, names the issuer and time, and is refused until the job has a number, client, site and dates and the revision a line. An issued revision is fixed: a change is a new revision, which supersedes the last. A project member taps Received on the issued revision, which keeps their name and time; a new revision is not yet received. No approval is asked. An equipment booking is `booked → cancelled`; two live bookings of one thing may not overlap, which the core checks in the booking's transaction.
