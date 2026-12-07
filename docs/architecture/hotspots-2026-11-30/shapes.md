# Shapes, moves and boundaries

No state changes: nothing here adds or alters a statechart. The core's stay in [`../core/statecharts.md`](../core/statecharts.md).

## The script

ci/gen.sh, whole. Slice 1 adds it with `lock` alone; slice 2 adds `put` and `screens`.

```sh
#!/bin/sh
set -eu
export LC_ALL=C
cd "$(dirname "$0")/.."

put() {
    if [ ! -f "$1" ] || ! printf '%s' "$2" | cmp -s - "$1"; then
        printf '%s' "$2" >"$1"
    fi
}

screens() {
    out=""
    for file in web/src/screens/*.ts; do
        [ -e "$file" ] || continue
        name=$(basename "$file" .ts)
        out="${out}export * as $name from \"./screens/$name.ts\";
"
    done
    put web/src/screens.ts "$out"
}

lock() {
    if [ -n "$(git ls-files --unmerged -- Cargo.lock)" ]; then
        git rev-parse --verify --quiet MERGE_HEAD >/dev/null || {
            echo "ci/gen.sh: Cargo.lock is conflicted outside a merge: take either side, then run this again" >&2
            exit 1
        }
        git show MERGE_HEAD:Cargo.lock >Cargo.lock
    fi
    cargo update --workspace --quiet
}

screens
lock
```

## Web

web/src/screen.ts, what every screen file is written against:

```ts
export type At = { path: string; rest: string[]; picked: string | null; which: string | null };

export type Drawn = At & { shell: Shell; fill: Fill };

export type Built<Read> = {
  page: (read: Read | undefined, at: Drawn) => Page | Promise<Page>;
  act?: (a: Action, at: At, read: Read | undefined) => Answer | undefined | Promise<Answer | undefined>;
};

export const one: <T extends string>(options: readonly T[], value: string | null, or: T) => T;

export const filtered: (a: Action, at: At) => Answer | undefined;
```

`rest` is the path after the destination and `picked` its first part. `read` is undefined when the host gave no loader: the screen draws its empty state. `act` answers the actions the screen owns (`filtered` is the `which` chips' answer) and returns undefined for the rest, which go to the host's `act`. A destination the host replaced in `screens` gets neither `page` nor `act` called.

A screen file exports `Read` and `screen` beside its data types and builder, as [`README.md`](README.md) shows. The generated list and the frozen `index.ts`, whole:

```ts
export * as approvals from "./screens/approvals.ts";
export * as crew from "./screens/crew.ts";
export * as orders from "./screens/orders.ts";
export * as planner from "./screens/planner.ts";
export * as projects from "./screens/projects.ts";
export * as reports from "./screens/reports.ts";
export * as today from "./screens/today.ts";
```

```ts
export { mount, openworks, type Mount, type Openworks, type Reads } from "./mount.ts";
export type { At, Built, Drawn } from "./screen.ts";
export * from "./screens.ts";
export type { Destination, Fill, Filler, Page, Screen, Shell, SlotName, Slots } from "./shell.ts";
export { theme } from "./theme.ts";
```

What `mount.ts` types from the list:

```ts
import * as screens from "./screens.ts";

type Screens = typeof screens;

export type Reads = { [K in keyof Screens]?: Screens[K]["screen"] extends Built<infer Read> ? Read : never };

export type Openworks = {
  shell?: () => Shell | Promise<Shell>;
  screens?: Partial<Record<Destination, Screen>>;
  slots?: Slots;
  read?: Reads;
  act?: (a: Action, path: string) => Answer | Promise<Answer>;
};

const built: { [K in keyof Screens]: K extends Destination ? { screen: Built<never> } : never } & Partial<Record<Destination, { screen: Built<never> }>> = screens;
```

The last line is the check that every file is named for a destination.

| Today | Afterwards |
|---|---|
| `today.ts`, `approvals.ts`, `orders.ts`, `planner.ts`, `projects.ts`, `crew.ts` in `web/src` | the same names in web/src/screens/ |
| `report.ts` in `web/src` | web/src/screens/reports.ts: the file takes its destination's name |
| `Data`, `Openworks.data`, `Openworks.report`, `Openworks.read` | `Reads`, `Openworks.read.<destination>` |
| `builtIn` in `mount.ts` | each screen's `screen.page` |
| `own`, the `which` and `open-setup` answers in `mount.ts` | `filtered` in `act` of orders and approvals; `open-setup` in `act` of today |
| `plans`, `rest`, `steer` in `mount.ts` | `act` of planner, over `at.rest` |
| `one` in `mount.ts` | web/src/screen.ts |
| `Order`, `OrderWhich`, `ReportDecided`, `PlannerAsk` and the other flat exports | `orders.Order`, `orders.Which`, `reports.Decided`, `planner.Ask` |

## Server

`routes.rs`. `Gate` and `Gate::refuses` stay as they are.

```rust
pub struct Route {
    pub method: &'static str,
    pub path: &'static str,
    pub gate: Gate,
    pub demo_only: bool,
    answerer: Answerer,
}

enum Answerer {
    Open(fn(&Server<'_>, &Asked) -> Answer),
    Known(fn(&Server<'_>, &Asked, &Caller) -> Answer),
}

impl Route {
    pub(crate) const fn anyone(method: &'static str, path: &'static str, answer: fn(&Server<'_>, &Asked) -> Answer) -> Self;
    pub(crate) const fn signed(method: &'static str, path: &'static str, answer: fn(&Server<'_>, &Asked, &Caller) -> Answer) -> Self;
    pub(crate) const fn person(method: &'static str, path: &'static str, answer: fn(&Server<'_>, &Asked, &Caller) -> Answer) -> Self;
    pub(crate) const fn on_demo(self) -> Self;
    pub(crate) fn answer(&self, server: &Server<'_>, asked: &Asked, caller: Option<&Caller>) -> Answer;
}

pub fn routes() -> impl Iterator<Item = &'static Route>;

pub fn find(method: &str, path: &str, demo: bool) -> Option<&'static Route>;
```

A path ending in `/` takes any rest, as today. `find` skips a `demo_only` route unless the server is the demo. `answer` gives 401 to a `Known` handler with no caller, which `Gate::refuses` has already ruled out.

What the build script emits into `OUT_DIR/collected.rs`, taken in by the server's `lib.rs`:

```rust
#[path = "<abs>/src/own/auth.rs"]
mod auth;

const OWN: &[&[routes::Route]] = &[auth::ROUTES, inbox::ROUTES, openapi::ROUTES];
```

| New place | Items of today's `server.rs` and `routes.rs` |
|---|---|
| `routes.rs` | `Gate`, `Route`, `find`, `routes`; `Own` and `own_routes!` are deleted |
| `server.rs` | `Mode`, `Server` with `new`, `serve`, `answer`, `init`, `reply`, `limited`, `route`; `ORG`; and, now `pub(crate)`, the fields `store`, `openworks`, `mode` and `write`, `trail`, `answered`, `failed`, `text` |
| src/own/auth.rs | `config`, `sign_in` as two handlers (issuer, and demo marked `on_demo`), `mint`, `sign_out`, `MEMBER` |
| src/own/inbox.rs | `inbox`, `close`, `propose`, `PROPOSE`, `OPEN`, `CLOSE`, `REOPEN` |
| src/own/openapi.rs | the one route |

Also in slice 4: the formatter gate's command gains `crates/openworks-server/src/own/*.rs`, and the docs watch in `.gatekeeper/config.toml` names the own files beside `routes.rs`, where the paths now are.

## Tests

A helper two test files use lives in the support folder's `mod.rs` as `pub`; one a single file uses stays in that file.

| New file in `crates/openworks/tests` | Holds |
|---|---|
| `projects.rs` | its first six tests, stages to archive |
| jobs.rs | the seven from `a_project_is_made_with_its_first_job_proposed` to the project that is done once every job is |
| tasks.rs | the four task tests |
| plans.rs | the three plan tests |
| spine.rs | the list, page, board and changes reads and the two import tests |
| spine/mod.rs | `Store`, its row helpers, `impl Tx`, `TestHost`, `status`, `set_up`, `project`, `field`, `read` |
| spine/projects.rs, jobs.rs, tasks.rs, plans.rs, reads.rs, imports.rs | the `impl Store` block of `project_rows` with `reaches`, `job_rows`, `task_rows`, `plan_rows`, `reads`, `imports` |
| `reports.rs` | kinds of hour, numbering, hours, progress, sums, the task with hours that is not archived |
| report_steps.rs | the statechart, void and restore, discard, the two prints |
| report_details.rs | weather, issues, photos |
| reporting/mod.rs | `Store`, `impl Tx` and the helpers two files use |

All 26 and 16 tests keep their names and bodies.

## Which module may call which

The crate layers stay as `arch.toml` has them.

| Module | May use | Enforced by |
|---|---|---|
| a screen file | `screen.ts`, `shell.ts`, Blocks; no other screen, not `mount.ts` | review against this ADR |
| `mount.ts` | the generated list, `screen.ts`, `shell.ts`, `theme.ts`; names no screen | its 100-line cap |
| `index.ts` | takes no new line | the arch gate's `frozen` |
| the generated list, `Cargo.lock` | written by the script only | the arch gate's `generated` |
| an own-routes file | `routes.rs`, the kernel's `pub(crate)` items, `tokens`, `issuer`, `http` | the compiler |
| `server.rs` | own routes only through `routes::find`, and `inbox::propose` for an assistant's write | its 260-line cap, review |
| a test file | the public API and the support folders | the compiler |
| a support folder | the public API | the 600-line cap keeps one from growing into every area's store |
