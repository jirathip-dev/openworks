# openworks

Open field and site work: sites, projects, jobs, planner, crews, daily reports.

## Intent

- One open core for field and site work: who works where, on what, with which crew and equipment, and what was done.
- Any trade, any country: the core names none; a pack brings a trade's words, fields and screens.
- Every write is accountable: each one leaves one audit row and one event, and every query on a `works` table is
  scoped by `org_id`.
- Runs anywhere: the core names no host; the suite passes with no pack installed.

## Non-goals

- No money: no prices, costs, rates, budgets or invoices. No column holds money.
- No payroll: hours are recorded, never paid.
- No purchasing: no orders to suppliers, no stock.
- No trade-specific data in the core: that lives in a pack.

## Layout

| Path | What |
|---|---|
| `crates/openworks-core` | the domain types and rules |
| `crates/openworks-db` | storage, over the core |
| `crates/openworks` | the library a host embeds |
| `crates/openworks-server` | the standalone server |
| `packs/example` | an example pack, never published |
| `web` | the web package |
| `migrations` | the database migrations |
| `templates` | the print and message templates |
| `contract` | the OpenAPI document, each template's data shape and each event's payload, as JSON |

## The standalone server

`openworks-server migrate`, then `openworks-server init <org name> <owner email>` (once: with an org already there it
answers that org's id), then `openworks-server serve`. It reads `OPENWORKS_DATABASE_URL`, `OPENWORKS_ISSUER` and
`OPENWORKS_CLIENT_ID` (any OIDC issuer), and optionally `OPENWORKS_ADDRESS` (`127.0.0.1:8080`), `OPENWORKS_WEB` (the
web bundle's folder, `web`), `OPENWORKS_FILES` (`files`) and `OPENWORKS_DUE_SECONDS` (`60`, how often due work runs).

`DEMO_MODE=1` runs the public demo instead: it starts only on a database the demo seed marked (a row in
`server.demo_seed`), needs no issuer, signs anyone in as a member by email, stores no files, shows a "Public demo, do not
enter real data" banner on every page and limits each client to 120 requests a minute. Every operation's text body is
capped at 1 MiB in any mode, files aside.

| Request | What |
|---|---|
| `POST /auth/sign-in` | `{"id_token", "org"}`: an ID token from the issuer for a member's email; answers `{"token"}` |
| `POST /auth/demo` | only with `DEMO_MODE=1`: `{"email", "org"}` of a member; answers `{"token"}` |
| `POST /auth/tokens` | a token for the person's assistant: it may read, and its writes wait in the inbox |
| `POST /auth/sign-out` | ends the token it is sent with |
| `GET /inbox`, `POST /inbox/<id>/confirm`, `POST /inbox/<id>/decline` | the person's open proposals |
| `POST <route>` | each route of `GET /openapi.json`, with `Authorization: Bearer <token>` |
| `GET <anything else>` | a file of the web bundle, else its `index.html` |

The server's Postgres tests run when `OPENWORKS_TEST_DATABASE_URL` names a database (the `main` and `server` ones are ignored unless run with `-- --include-ignored`); CI's `local/postgres` gate sets it.

## Checks

`./.gatekeeper/run check` runs every gate (packs core, rust and ts), the same locally, in a lane and in CI. The
layers and bans live in `.drover/arch.toml`: no self-hosted runner in a workflow, no money word in the schema or the
code, no trade word in the core, the database crate or a migration. CI is `.github/workflows/ci.yml` alone, on
GitHub-hosted runners, with read-only permissions; a fork's pull request gets no secret.

## Releases

The four crates and `openworks-web` share one version, the workspace's in `Cargo.toml`. Once `ci` is green on `main`,
`.github/workflows/release.yml` tags `v<version>` and writes its changelog from the merged PRs' titles, unless that tag
exists, then publishes `openworks-core`, `openworks-db`, `openworks-server` and `openworks` to crates.io and
`openworks-web` to npm from that tag, skipping a package whose version is there already. It needs the repo secrets
`CARGO_REGISTRY_TOKEN` and `NPM_TOKEN` and fails naming the missing one before anything is published. The
`local/publish` gate dry-runs both publishes on every pull request. The `local/surface` gate fails a
change that drops or changes a public Rust item, a `web` declaration or a `contract` entry of the last release unless
the version makes it a breaking release.

## Branch protection

On `main` and `staging`:

- Require a pull request before merging; no direct pushes, no force pushes, no deletions.
- Require status checks to pass, with `gates / done` as the required check, and the branch up to date.
- Apply the rules to administrators too.

## License

Apache-2.0
