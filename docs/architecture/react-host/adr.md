# ADR: a React host draws openworks' screens as data (#313)

## Summary

Decision: Screens stay built in the browser. The web package gives a host five plain functions (which screen a path is, load its data, build the screen, answer its actions, name its cache entry); `mount()` and a React host both call them, so no screen exists twice. The host brings its own fetch (so its sign-in is the only one), its own router and its own cache.
Slices: five follow-up PRs: (1) one shape for every screen and the five functions, (2) the package's two entry points and the bans that keep React out, (3) the fetch seam with the Job orders loader, (4) the Today loader, (5) the example host with its CI test.
Open questions: none; the owner answered both yes (amendment 2026-12-07). (a) The example host takes React, React DOM, TanStack Router and Query and a DOM for node tests as dev-only tools of `examples/react-host`; 25 lockfile packages, never in the published package. (b) Blocks' React adapter still draws `lines`, `heat` and `chart` as a fallback; a Blocks issue to draw them natively is filed after Blocks' chart merge. Slice 5 pins the Blocks release that ships it, and only then takes the daily report's crew lines off the example's fallback list.

## Question

A host written in React with TanStack Router and Query wants openworks' default screens inside its own routes, drawn by `@jirathip-dev/blocks/react`, signed in once, with its own panels in them. What does `openworks-web` export so that host and `mount()` share every screen, and where are the screens built: in the browser, as today, or by the Rust server?

## What the code says today

- `openworks()` in `web/src/mount.ts` already turns a path into a Blocks screen and an action into an answer without touching the DOM. Only `mount()` beside it touches the page: it listens to `hashchange`, reads `location.hash`, and appends a page-wide style to `document.head`.
- A screen loads and builds in one step: `async (fill) => page(await read())`. A caller cannot hold the data without building, so nothing but the screen itself can cache it.
- The package holds no client. Every reader is a function the host passes (`data`, `read`, `report`, `shell`); nothing in `web/src` fetches, and nothing signs in.
- It cannot be imported by name: `npm pack -w web --dry-run` lists the `.ts` sources and the tests, and the `package.json` has no `exports` and no `main`.
- The one entry, `web/src/index.ts`, imports Blocks' HTML shell through `mount.ts`: 78 KB gzipped that a React host would carry beside the 61 KB adapter.
- The rail's links are `#today` hashes. Every other move inside a screen is already a tap's `open` with a path.
- The library is `handle(&Request) -> Response`, with no thread and no clock. The standalone server answers one connection at a time (`serve` in `crates/openworks-server/src/http.rs`). No crate depends on Blocks' crate.
- The screens are 1,123 lines of TypeScript with 503 lines of tests, held to 22 approved design screens.
- Blocks names two modes. In server-driven mode a Rust server builds screens and pushes row changes over a stream to the HTML shell or the Swift view. In client-built mode TypeScript builds the screen and the React adapter draws it. The adapter's entry in 2.2.0 exports a view for a whole screen and no stream client.
- No release tag exists, so the surface gate holds no web name yet: reshaping the exports costs no breaking release today.
- #166 (answered) moves each screen into a file of its own under a screens folder with a generated list, and says of its entry type: "#313 may change what an entry holds".

## Options

### How a host draws

| | 1. `mount()` in an empty div per route | 2. openworks ships React components | 3. Screens as data, the host draws them |
|---|---|---|---|
| A redraw | everything is drawn again: typed text and focus are lost (Blocks measured it) | React keeps both | React keeps both (run here: the same input element, focused, its text kept) |
| The router | `mount()` runs its own on the hash, beside the host's | a router and a cache get chosen inside the package | the host's only |
| The page | a page-wide style in `document.head`; a second renderer | clean | clean |
| The host's context (auth, cache) | does not reach inside | reaches | the screen is the host's own component |
| React in `openworks-web` | no | yes, and the wiring again for the next framework | no |
| What the host writes | a div and a call per route | a component per route | one route for every destination, written once |

### Where screens are built

| | C. In the browser (today) | S1. Server-driven, with the stream | S2. Server-built, fetched whole |
|---|---|---|---|
| Slots | data the host passes, from where it already holds its data; one path for both callers | a pack fills them in Rust; a React host's own panel gets into a server-built screen only by a second, client-side splice | as S1 |
| Embedding hosts | any server that mounts the router works as it is; the host caches typed data it can also show on its own screens | every host holds a screen per device and an open stream; `handle` and the one-at-a-time server cannot; the React adapter has no stream client, so a React host is back to option 1 | works over request and response; the host caches opaque screens, and one that keeps its own screens still needs the data reads: two APIs kept in step |
| Duplicated screen code | none: one builder, two callers | none, after 1,123 lines and their tests are rewritten in Rust, with Blocks' crate in a published crate | as S1; the crate's wire version must also match every host's Blocks pin |
| Browser work | fetch JSON and build: 0.025 ms for 500 orders | least: apply the changes | no build; 1.8 times the bytes (90,655 against 50,248 for 500 orders) |
| It alone gives | | live push; a screen built in one transaction; a native app drawing the same screens | one transaction; a native app |

## Decision

1. **Screens stay built in the browser (C).** The hosts this issue is for draw with the React adapter, which takes a whole screen and has no stream: S1 gives them nothing and S2 only moves the builder. The browser's work is not the cost (0.025 ms). Slots and data stay where the host holds its own. What C does worse, several reads stitched together in the browser, is fixed where it bites by one screen-shaped read on the server (as `/today/get` already is), answering plain JSON: the server shapes the data, TypeScript shapes the screen. Rules stay in Rust; a loader only reshapes. Weigh S2 again the day a native app must draw these screens; #304's phone apps are web pages and call `mount()`.

2. **Option 3: five functions over one entry per screen.** A screen file exports `none`, `load`, `page` and `act` ([`shapes.md`](shapes.md)); loading and building come apart, so `page` is pure. `place`, `key`, `load`, `screen` and `act` find the entry by destination. `mount()` becomes their caller, a React host is another, and `openworks()` is deleted.

3. **Two entry points, built by `tsc`.** `openworks-web` has no DOM, no React and no router; `openworks-web/mount` adds the hash router, the rail and Blocks' HTML shell. `prepack` builds both with the `tsc` already pinned; nothing new is installed. `@jirathip-dev/blocks` moves to an exact peer dependency: a host that draws with the adapter must use the same copy, and a second copy then fails at install, not as a type error in its route.

4. **Slots are the same data for both.** `Slots` is passed to `screen()`; a React host computes it while rendering, and `mount()` also takes a function of the place. Replacing a destination is a route of the host's own in React and `screens` in `mount()`. An action from a slot is not openworks' own, so it reaches the host.

5. **openworks owns paths, the host owns the router.** The eight heads and what follows them are a table in [`shapes.md`](shapes.md). `place(path)` is null off the table, which is the host's 404. A screen moves only by `open`; the host maps the path under its prefix and navigates. An embedded screen has no rail: the host draws its menu from `destinations`.

6. **One sign-in: the host's fetch is the only way out.** `Send` is the router's request without its credential; the host writes it over its own session, and its server already turns that credential into a caller (`Host::who`). The package never holds a token and never draws a sign-in; a 401 is a `Refusal` the host turns into its own redirect. Reason: a second sign-in would be a second session to keep in step with the first. Handover with #304: it writes the standalone `Send` (the token kept once per origin, so every path app shares it) and passes it to `mount()`; it adds nothing to a screen.

7. **The host's query layer owns loading, caching and refresh.** `load` holds nothing; `key(at)` names the entry; after an action answers `changed` the host invalidates `key()`. Reason: the host's panels and openworks' screens show the same jobs, and two caches would go stale apart; the host already has retry, refetch and prefetch, and the package stays free of a query library. Standalone, `mount()` loads on every draw as today. A redraw keeps focus because `page` gives the same ids for the same data and the host keeps one view mounted while the next screen arrives.

8. **An example host proves it in CI**, as the example pack proves the pack interface: a private workspace drawing Today and Job orders through `blocks/react`, with the example pack's panel on Today, against a canned server. Its test holds five things: both screens draw with no fallback and no check fault, the pack's panel among them; typed filter text and focus survive a write and its refresh; a tap and a chip move the host's router and nothing reads the hash; every call carries the host's session and a 401 lands on the host's sign-in route; and the list of blocks React draws as fallbacks, per default screen, equals a committed list.

## Consequences

- The host API changes once more before the first release: readers move behind `load`, `mount` moves to its own entry, `openworks()` goes. #166's web slice and slice 1 edit the same files, in that order.
- A host writes one route by hand, the one in [`README.md`](README.md), where option 2 would hand it a component. In return the screen is its own component: its router, cache, auth and error views apply without a bridge.
- There is no live push. A screen is as fresh as the host's cache policy makes it (refetch on focus, an interval, after a write).
- Loaders are new work: none exists. Slices 3 and 4 write two; each other destination's comes with its area. Until a destination has one, a host passes its own data, as now.
- The typed client is written by hand, one file per area, and checks each reply where it arrives. The OpenAPI document types only `id` and `ext` today; generating the client waits for a contract that types bodies.
- Three kinds draw as a fallback row in React with Blocks 2.2.0: `lines`, `heat`, `chart`. Today and Job orders are unaffected; the daily report's crew lines are an input, so that screen cannot be filled in a React host until Blocks draws it (answered b: a Blocks issue draws it; slice 5 pins that release). The committed list in the example's test makes the gap fail loudly when it changes.
- Blocks' `check()` becomes part of the web tests, since `screen()` returns a checked screen. It faults today on Job orders and Projects, where the screen and its table share an id; slice 1 renames one of each pair and the design fixture follows.
- A host must pin Blocks at exactly the version `openworks-web` names. Moving that pin is a release of openworks.
- The example's test runs node with the browser export condition, because TanStack Router loads its server build under node's.
- Found on the way, not fixed here: five `open` targets that no place answers ([`shapes.md`](shapes.md)); `mount()`'s page-wide style in `document.head`.

## Follow-up issues

Each is one PR. 1 to 5 are a chain; the last two stand alone.

| | Title | Holds | After |
|---|---|---|---|
| 1 | web: one entry shape and the five functions | `Entry`, `View`, `Done`, `At.at`; each screen's `none`, pure `page`, `act` answering `Done`; `draw.ts`; `mount()` over it; strict `place`; tests: every built screen passes `check()`, every `open` is a place but the five listed, equal data gives an equal screen. No screen changes what it draws | #166's web slice |
| 2 | web: a main entry and a mount entry, built by tsc | `exports`, `files`, `prepack`; `mount` and `theme` leave the main entry, `look` joins it; Blocks as an exact peer; the slice 2 bans; a test that packs the tarball and imports both entries from an empty project | 1 |
| 3 | web: `Send`, `Refusal` and the Job orders loader | the client folder with the job orders calls over `/job-orders/list` and `/job-orders/get`; `load` and the first write for Job orders; `mount()` asks the screen again after `changed`; tests against a canned `Send` | 1 |
| 4 | web: the Today and shell loaders | calls over `/today/get`, `/jobs/board` and the approvals reads; the shell's organisation name and waiting count | 3 |
| 5 | example: a React + TanStack host in CI | the example workspace, the example pack's `pack-today` filler, the gate file, the five cases of decision 8; the reasons in `.gatekeeper/deps.toml` and the owner's `Deps:` line for the lockfile growth; `knip.json`, the `ts` projects and the root workspaces each gain the folder | 2, 4 |
| | screens: five opens with no place | a home for `/jobs/<id>`, `/sites/<id>`, `/crews/<id>`, `/equipment/<tag>` and the job of `/reports/new?job=`; the list in slice 1's test shrinks to none | 1 |
| | blocks: the React adapter draws `lines`, `heat` and `chart` | filed on Blocks after its chart merge (answer b); then a pin bump to the release that ships it here and three lines off the example's list | |

## Hot files

| File | Class | Becomes |
|---|---|---|
| `web/src/index.ts`, `web/src/mount.ts` | a central list and a switchboard, 10 and 14 predicted conflicts | already decided by #166: a screens folder, a generated list, the first frozen, the second capped. Slice 1 edits the frozen file's five lines in place, which the check allows, and keeps the second under its cap |
| the client's calls (new) | would be a central list | never one: a file per area in a collected folder, imported by the screen that uses it; no index |
| CI and docs | split per area | a gate file of its own in `.gatekeeper/gates/`, already a collected folder; the example's notes in a README of its own, since the root README is at its 80-line cap |

## The `.drover/arch.toml` lines

Slice 2 adds:

```toml
[[ban]]
pattern = "from \"react"
paths = ["web/**", "packs/*/web/**"]
reason = "openworks-web has no React: a React host draws the screens with Blocks' adapter in its own code"

[[ban]]
pattern = "\"react"
paths = ["web/package.json"]
reason = "openworks-web has no React dependency, peer or dev"

[[ban]]
pattern = "@tanstack"
paths = ["web/**", "packs/*/web/**"]
reason = "openworks-web has no router and no query library: the host brings its own"

[[ban]]
pattern = "blocks/shell"
paths = ["web/src/**", "packs/*/web/**"]
except = ["web/src/mount.ts"]
reason = "only mount() draws with the HTML shell: a screen is data any renderer draws"

[[ban]]
pattern = "location.hash"
paths = ["web/src/**", "packs/*/web/**"]
except = ["web/src/mount.ts"]
reason = "openworks reads no URL: the host's router owns it and hands over a path"
```

Slice 3 adds:

```toml
[[collect]]
dir = "web/src/client"
glob = "*.ts"

[[ban]]
pattern = "fetch("
paths = ["web/src/screens/**", "web/src/client/**", "web/src/draw.ts", "packs/*/web/**"]
reason = "a screen reaches the server only through the Send it is handed: the host's sign-in is the only one"
```

Slice 5 adds:

```toml
[[ban]]
pattern = "openworks-web/mount"
paths = ["examples/react-host/**"]
reason = "the example host proves the React way: it never falls back to mount()"

[[ban]]
pattern = "web/src/"
paths = ["examples/react-host/**"]
reason = "a host imports the package by name, as a real one must"
```

No `frozen` or `generated` line is added: #166's cover the two lists, and nothing here makes a third.
