# Hot files, week of 2026-11-30: thirteen files, four kinds (#166)

## Summary

Decision: Only two of the thirteen files make PRs collide: the web package's export list and its screen switchboard (24 predicted conflicts between them). Each default screen becomes one file in a folder and a small script writes the list, so a screen PR touches only its own file. The server's own routes move into a folder the same way, and Cargo.lock is declared generated and rewritten by that script. The other nine are tests and manifests, which PRs touch by nature: they leave the list under size caps, and the two oversized test files are split by area.
Slices: four PRs, none changing behaviour: (1) the lock file, the manifests and two freezes that never bit, as this issue's own PR; then as follow-up issues (2) the web screens folder, (3) the test files split by area, (4) the server's routes folder.
Open questions: one. The web slice renames the host's three loader options into one `read` group before #313 decides the screens' final export shape. Land it now (my default: ten queued screen issues would otherwise keep colliding in the two files), or hold it for #313?

## Files here

- [`adr.md`](adr.md): the question, the options, the decision, its consequences, the `arch.toml` lines per slice.
- [`shapes.md`](shapes.md): the types, what the script writes, where every item moves, which module may call which.
- The first conversion, which this one builds on: [`../hot-files/adr.md`](../hot-files/adr.md).

## The thirteen files

| File | PRs | Why PRs edit it | Becomes |
|---|---|---|---|
| `web/src/index.ts` | 7, 10 predicted conflicts | one export line per screen | five fixed lines, frozen |
| `web/src/mount.ts` | 6, 14 predicted conflicts | each screen's loader option, draw call and actions | 73 generic lines, capped at 100 |
| `crates/openworks-server/src/server.rs` | 5 | each own route's dispatch arm, handler and SQL | the kernel, about 220 lines, capped at 260 |
| `Cargo.lock` | 5 | cargo rewrites it | generated |
| `crates/openworks-server/Cargo.toml` | 5 | dependencies, release fields | capped at 40 lines |
| `web/package.json` | 5 | version, dependencies | capped at 40 lines |
| `crates/openworks/tests/projects.rs` | 7 | five areas' tests and their fake store, 1,603 lines | five test files and a store folder |
| `crates/openworks/tests/reports.rs` | 6 | three slices of report tests and their store, 876 lines | three test files and a store folder |
| `crates/openworks/tests/clients_and_sites.rs` | 6 | helper moves while the suite was young, 198 lines | stays, under the test cap |
| `crates/openworks/tests/files_and_numbers.rs` | 5 | the same, 312 lines | stays, under the test cap |
| `crates/openworks-server/tests/server.rs` | 7 | a test per server fix, 224 lines | stays, under the test cap |
| `crates/openworks-server/tests/reports.rs` | 6 | a Postgres test per report query, 230 lines | stays, under the test cap |
| `crates/openworks-server/tests/http.rs` | 5 | a test per HTTP fix, 138 lines | stays, under the test cap |

## How the code reads afterwards

A host gives every default screen its loader under one name, the destination's:

```ts
mount({
  root,
  shell: () => api.shell(),
  read: {
    today: () => api.today(),
    orders: (picked) => api.orders(picked),
    reports: () => api.report(),
    planner: (ask) => api.plan(ask),
  },
  act: (action, path) => api.act(action, path),
});
```

A screen's types are read through its name, so no two screens can clash and no alias is needed:

```ts
import type { orders, Reads } from "openworks-web";

const load: Reads["orders"] = (picked) => api.orders(picked);
const draft: orders.Order = { no: "JO-216", job: "Gatehouse repair", site: "Gatehouse", crew: null, due: "2026-12-08", status: "draft" };
```

A new default screen is one new file, web/src/screens/visits.ts, named for its destination. It ends with its loader's type and its entry:

```ts
export type Read = () => Visits | Promise<Visits>;

export const screen: Built<Read> = {
  page: async (read, at) => visits((await read?.()) ?? none, one(which, at.which, "open"), at.fill),
  act: filtered,
};
```

Then `sh ci/gen.sh` adds its line to the list. Nobody writes that line by hand:

```ts
export * as visits from "./screens/visits.ts";
```

A new server route is declared beside its handler, in a file of crates/openworks-server/src/own/. The constructor fixes who may call it, so a handler that needs a caller always gets one:

```rust
pub(crate) const ROUTES: &[Route] = &[
    Route::person("GET", "/inbox", inbox),
    Route::person("POST", "/inbox/", close),
];

fn inbox(server: &Server<'_>, _: &Asked, caller: &Caller) -> Answer {
```

The server answers any of them with the same lines:

```rust
let caller = match route.gate {
    Gate::Anyone => None,
    Gate::Signed | Gate::Person => self.store.who(asked.bearer()),
};
route.gate.refuses(caller.as_ref()).unwrap_or_else(|| route.answer(self, asked, caller.as_ref()))
```

An area's tests are a file of their own over the shared fake store:

```rust
mod memory;
mod spine;

use memory::{ok, send};
use spine::{TestHost, set_up, win};

#[test]
fn a_job_follows_its_statechart() {
```

A conflict in Cargo.lock or in the screens list is never merged by hand. Settle the manifests, then:

```sh
sh ci/gen.sh && git add Cargo.lock web/src/screens.ts
```

## Layout

```
ci/gen.sh                              writes web/src/screens.ts and settles Cargo.lock
web/src/
  index.ts                             frozen: five export lines
  screens.ts                           generated: one line per file of screens/
  screen.ts                            At, Drawn, Built, one, filtered
  mount.ts                             place, openworks, mount; names no screen
  screens/<destination>.ts             7 today: approvals crew orders planner projects reports today
crates/openworks-server/
  build.rs  collect.rs -> build/       src/own/*.rs: `mod x;` and OWN
  src/routes.rs                        Gate, Route, find, routes
  src/server.rs                        the kernel: Server, serve, answer, init, write, trail
  src/own/auth.rs  inbox.rs  openapi.rs
crates/openworks/tests/
  projects.rs jobs.rs tasks.rs plans.rs spine.rs      were projects.rs
  spine/mod.rs  spine/<area>.rs                       its fake store, by area
  reports.rs report_steps.rs report_details.rs        were reports.rs
  reporting/mod.rs                                    its fake store
```

## Slices

Each is one PR and changes no behaviour. Slice 1 is this issue's PR. Slices 2 to 4 are follow-up issues blocked on this one, so the list stays covered until the last lands; they touch different files and can run side by side.

1. **Lock, manifests, freezes.** ci/gen.sh with the lock step; `Cargo.lock` generated; the crate manifests and `web/package.json` shared under a cap; the two `[[collect]]` tables that lift a freeze removed.
2. **Web screens.** The folder, web/src/screen.ts, the generated list, the generic `mount.ts`, the frozen `index.ts`; the five web test files change their imports and loader options only.
3. **Tests.** `projects.rs` and `reports.rs` split as in [`shapes.md`](shapes.md); every test file under a 600-line cap.
4. **Server routes.** The build script, src/own/, `Route`; `Own` and its macro deleted; `server.rs` capped.

## What was run

In a scratch clone at `5ed9170`, with slice 2 built and every `arch.toml` line of [`adr.md`](adr.md) added:

| Run | Result |
|---|---|
| `node --test web/test/*.test.ts`, before and after | 33 of 33 pass both times; the tests changed only their imports and `data`/`report` to `read` |
| `tsc -p web` | clean; `mount.ts` goes from 120 lines to 73, `index.ts` from 10 to 5 |
| `tsc` with a loader of the wrong type in `read` | fails, naming the screen's `Read` |
| `tsc` with a file in the folder not named for a destination | fails in `mount.ts` |
| `drover arch-check` with every line of the ADR | 3 violations, the three files slices 3 and 4 shrink: `server.rs` 401 over 260, `projects.rs` 1,603 and `reports.rs` 876 over 600 |
| the same with slice 1's lines alone | 0 violations |
| a line added by hand to the generated list | fails: differs from what the script writes |
| a dependency added to a manifest, lock untouched | fails the same way on `Cargo.lock` |
| a line added to each of the four frozen Rust files, today's `arch.toml` | the database and app `lib.rs` fail; the core's `lib.rs` and `tests/router.rs` pass |
| the same with slice 1's `arch.toml` | all four fail; a new file in the core's `src` or the app's `tests` still passes |
| a line added to the frozen `web/src/index.ts` | fails |
| two branches that each add a screen, merged | lines apart merge by themselves and match the script; neighbouring lines conflict and the script settles them |
| two branches that each add a dependency to one crate, merged | manifest settled by hand, then the script leaves a lock `cargo metadata --locked` accepts |
| `cargo update --workspace` on an unchanged tree | 0.3 s, `Cargo.lock` byte for byte the same |
| the server's `Route` shape as a toy crate, `rustc --edition 2024` with warnings denied | builds and answers: 200 with a caller, 401 without |

Not run: slices 3 and 4 as real code (both move code without changing it; the collector they use has built three crates since #56), the `ts/knip` and `ts/oxlint` gates on the new web files, and the arch gate on a CI machine, where its leg must find `cargo`.
