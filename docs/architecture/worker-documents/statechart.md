# Statecharts

Three things have state. Only the second is stored. Why: [`adr.md`](adr.md). Shapes: [`shapes.md`](shapes.md).

## A worker's standing on one document type

Worked out on each read by `Standing::of`; never stored. "Today" is the company's day: the read's time shifted by the company's UTC offset.

```mermaid
stateDiagram-v2
    [*] --> missing
    missing --> valid: upload (no expiry, or an expiry after today)
    missing --> expired: upload (an expiry of today or before)
    valid --> expired: the company's day reaches the expiry day (no write)
    valid --> valid: replace (no expiry, or an expiry after today)
    expired --> valid: replace (no expiry, or an expiry after today)
    valid --> expired: replace (an expiry of today or before)
    expired --> expired: replace (an expiry of today or before)
```

Nothing leads back to missing: a document is never deleted. A document with no expiry never leaves valid except by a replace.

The boundary, for a document that expires on 10 March in a company at +07:00:

| The read's time | The company's day | Standing |
|---|---|---|
| 9 March 16:59 UTC | 9 March | valid |
| 9 March 17:00 UTC | 10 March | expired |

## A kept row

Stored, as the `replaces` link of the row that follows it.

```mermaid
stateDiagram-v2
    [*] --> current: upload, or replace of the row before it
    current --> replaced: replace (a new row names this one)
    replaced --> [*]
```

A replaced row is final: it is never current again, never edited and never deleted. It shows under Earlier versions with the replacing row's author and time, and View still opens its file. There is no restore.

## A seat's chip

Worked out on each read by `Standing::all_valid` over the types the seat needs: the job's, plus those of the seat's title.

```mermaid
stateDiagram-v2
    [*] --> none: nobody in the seat
    none --> valid: a person is seated and every needed type stands valid
    none --> not_valid: a person is seated and a needed type is missing or expired
    valid --> not_valid: a document expires, or the job needs a type the person lacks
    not_valid --> valid: upload or replace, or the job stops needing the type
    valid --> none: the seat is emptied
    not_valid --> none: the seat is emptied
```

Both `valid` and `not_valid` open the popover. Neither stops the seat being saved.
