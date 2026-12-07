# ADR: hot files, week of 2026-11-30: lists become folders, the rest is capped (#166)

## Summary

Decision: Only two of the thirteen files make PRs collide: the web package's export list and its screen switchboard (24 predicted conflicts between them). Each default screen becomes one file in a folder and a small script writes the list, so a screen PR touches only its own file. The server's own routes move into a folder the same way, and Cargo.lock is declared generated and rewritten by that script. The other nine are tests and manifests, which PRs touch by nature: they leave the list under size caps, and the two oversized test files are split by area.
Slices: four PRs, none changing behaviour: (1) the lock file, the manifests and two freezes that never bit, as this issue's own PR; then as follow-up issues (2) the web screens folder, (3) the test files split by area, (4) the server's routes folder.
Open questions: one. The web slice renames the host's three loader options into one `read` group before #313 decides the screens' final export shape. Land it now (my default: ten queued screen issues would otherwise keep colliding in the two files), or hold it for #313?

## Question

Thirteen files took 5 to 7 of the last 59 merged PRs each. Which of them are lists, which are written by a tool, which are code that PRs touch by nature, and what takes each off the list without moving the collisions into another file?

## Where it stands

- Only `web/src/index.ts` and `web/src/mount.ts` have predicted conflicts, 10 and 14. None of the thirteen cost an update round. The 14-day window holds most of the repo's life, so the counts include each file's first weeks.
- `index.ts` is one export line per screen, with three aliases (`OrderWhich`, `ReportDecided`, `PlannerAsk`) because screens share type names. `mount.ts` holds, for every screen, its import, its loader option, its draw call and its actions. The six screen PRs put loaders in three places: `data`, `report` and `read`.
- The web package has no build step: it is published as source. Nothing can collect a folder at build time, as the three Rust crates do since #56.
- `server.rs` holds the kernel (serve, answer, init, the audit trail) and every own route's handler and SQL. A new route edits the `Own` list and two matches in `routes.rs` and a third match in `server.rs`.
- `crates/openworks/tests/projects.rs` is one fake store and the tests of five areas (projects, jobs, tasks, plans, the reads and import). Its store already has a function per area.
- What comes next: three open PRs (#140, #144, #170) change `Cargo.lock`, and #144 also edits `projects.rs`; ten queued issues (#302 to #310, #312) are about screens; #313 will decide how a host draws them.
- How drover counts, read in its source: a file leaves the list when it is gone, or listed `frozen`, `generated` or `shared`; a file that only gets quieter stays for 14 days. A `shared` file needs a `[[size]]` rule. The check runs `generate` itself, in the lane and in CI.
- Found on the way: a frozen file whose path a `[[collect]]` glob matches is not checked. Two of #56's four freezes never bit, the core's `lib.rs` and `crates/openworks/tests/router.rs`; #81, #96 and #114 added 34 lines to the second.
- No release tag exists, so the surface gate holds no web or server name yet.

## Options

**A. Mark all thirteen `shared` under caps.** One block of config. The two web lists keep colliding, and the next ten screen PRs meet there.

**B. Make everything a folder**, tests included: a fake per table, a test file per behaviour. It rewrites more than 5,000 lines of tests that never conflicted.

**C. Each file by its kind** (chosen): lists become folders, the lock file is generated, code that PRs touch by nature is capped. Two finer choices inside it:

- *How the web folder is collected.* Importing a screen by name at run time needs no list, but loses the loaders' types and depends on the host's bundler. Letting the host pass its screens moves the list into every host. A checked-in list written by a script keeps the types and the defaults (chosen); two PRs that add neighbouring lines still conflict there, and the script settles it.
- *How far the server goes.* Splitting `server.rs` by concern alone leaves the route list and its three matches. A collected folder, as the app crate has for its areas, leaves none (chosen).

## Decision

**D1. One script writes what tools write.** `sh ci/gen.sh` writes the screens list from the folder and settles `Cargo.lock` with `cargo update --workspace`, which changes nothing in a lock that already fits the manifests. In a merge with the lock conflicted it starts from the incoming side. It is plain `sh`, needs no build and writes a file only when its bytes change.

**D2. A default screen is one file** in web/src/screens/, named for its destination. It exports its data types, its loader's type `Read` and its entry `screen`: how the page is built from what the loader gives, and the actions it answers itself. The generated list has one line per file. `mount.ts` finds the entry by the path's destination and names no screen; `Openworks.read` is typed from the list, so `data`, `report` and the old `read` become `read.<destination>`. `index.ts` re-exports the list: a screen's types are read as `orders.Order`. Shapes are in [`shapes.md`](shapes.md). #313 may change what an entry holds; it then edits one type and each screen's own file.

**D3. An own route is declared beside its handler** in crates/openworks-server/src/own/, collected by the build script the other three crates use. `Route` replaces the `Own` enum: its constructor names who may call it and takes a handler of the matching type. `server.rs` keeps the kernel and looks a route up instead of matching on it.

**D4. Tests are shared under a cap.** Every Rust test file is capped at 600 lines, like source. `projects.rs` and `reports.rs` are over it and are split by area, their fake stores moving to support folders that are split the same way. The other five test files stay as they are.

**D5. Manifests are shared under a cap** of 40 lines: the crates' `Cargo.toml` files and `web/package.json`.

**D6. The two freezes are made real.** The `[[collect]]` tables for the core's `src` and the app's `tests` are removed. Neither freeze is a glob, so new files in those folders pass without them.

## Consequences

- A screen PR edits its own file. A new screen adds a file, a line the script writes and, for a new destination, its line in the rail in `web/src/shell.ts`.
- The host API changes once: loaders move under `read`, flat type names move under the screen's name, the three aliases go. After the first release this would be a breaking change; today the surface gate passes.
- `mount.ts` erases the loaders' types in one place, two casts, to look an entry up by a path. Everything a host or a screen writes stays typed.
- `openworks_server::Own` is replaced by `openworks_server::routes()`. Own routes are found in file-name order; no two share a method and path.
- The server gains a build script, the fourth; the formatter gate names its folder. `tests/routes.rs` keeps its literal table of every route and gate: a route that changes who may call it must show in a test's diff.
- The app crate's test targets go from 15 to 21. An area PR on jobs and one on tasks no longer share a test file, and share the store's folder only through their own files.
- The arch gate now runs `cargo`, for 0.3 s. Its leg has no Rust setup of its own; it uses the one on the machine, and fails naming the command where there is none.
- `tests/router.rs` takes no new line from slice 1 on. A router test that must be added goes in a new test file, as #56 decided. A PR in flight that appends to it is told so by the gate.
- A capped file that reaches its cap fails the check: `mount.ts` and `server.rs` have room for fixes, not for a screen or a route.
- One update round each for PRs open when a slice lands and touching what it moves: today #144 for slice 3.
- Not converted, because nothing lists them: the rail's `links` and the slot names in `web/src/shell.ts`, the `package-lock.json`, the Postgres gate's list of test targets, the README's request table.

## The `.drover/arch.toml` lines

Top-level keys go before any table. Each block is what that slice's PR adds or changes.

Slice 1. It also deletes the two `[[collect]]` tables whose `dir` is `crates/openworks-core/src` and `crates/openworks/tests`.

```toml
generated = ["Cargo.lock"]
generate = "sh ci/gen.sh"
shared = ["Cargo.toml", ".drover/arch.toml", ".drover/rules.md", "README.md", "crates/*/Cargo.toml", "web/package.json"]

[[size]]
paths = ["crates/*/Cargo.toml", "web/package.json"]
max_file_lines = 40
```

Slice 2, web. `frozen` gains `web/src/index.ts`, `generated` gains the list, `shared` gains `web/src/mount.ts`.

```toml
frozen = [
    ".github/workflows/ci.yml",
    "crates/openworks-core/src/lib.rs",
    "crates/openworks-db/src/lib.rs",
    "crates/openworks/src/lib.rs",
    "crates/openworks/tests/router.rs",
    "web/src/index.ts",
]
generated = ["Cargo.lock", "web/src/screens.ts"]

[[collect]]
dir = "web/src/screens"
glob = "*.ts"

[[size]]
paths = ["web/src/mount.ts"]
max_file_lines = 100
```

Slice 3, tests. `shared` gains the glob.

```toml
[[size]]
paths = ["crates/*/tests/**/*.rs"]
max_file_lines = 600
```

Slice 4, server. `shared` gains `crates/openworks-server/src/server.rs`.

```toml
[[collect]]
dir = "crates/openworks-server/src/own"
glob = "*.rs"

[[size]]
paths = ["crates/openworks-server/src/server.rs"]
max_file_lines = 260
```

With all four merged, `shared` reads:

```toml
shared = [
    "Cargo.toml",
    ".drover/arch.toml",
    ".drover/rules.md",
    "README.md",
    "crates/*/Cargo.toml",
    "crates/*/tests/**",
    "crates/openworks-server/src/server.rs",
    "web/package.json",
    "web/src/mount.ts",
]
```
