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
web bundle's folder, `web`), `OPENWORKS_FILES` (`files`) and `OPENWORKS_DUE_SECONDS` (`60`, how often due work runs). The public demo (`DEMO_MODE=1`: a seeded sandbox org per visitor, at most `DEMO_MAX_ORGS`, reset nightly) is in [docs/demo.md](docs/demo.md); one command seeds a local database for it: `openworks-server demo-seed <owner email>`.

| Request | What |
|---|---|
| `POST /auth/sign-in` | `{"id_token", "org"}`: an ID token from the issuer for a member's email; answers `{"token"}` and sets it as a `Secure` cookie for the whole domain, so put HTTPS in front of the server |
| `POST /auth/tokens` | a token for the person's assistant: it may read, and its writes wait in the inbox |
| `POST /auth/sign-out` | ends every sign-in of the person on every device (an assistant's token stays) |
| `GET /inbox`, `POST /inbox/<id>/confirm`, `POST /inbox/<id>/decline` | the person's open proposals |
| `POST <route>` | each route of `GET /openapi.json`, with `Authorization: Bearer <token>` or the same-origin sign-in cookie |
| `GET <anything else>` | a phone app's manifest, icons or page (`/site/`, `/reports/`, `/delivery/`), else a file of the web bundle, else its `index.html` |

The server's Postgres tests run when `OPENWORKS_TEST_DATABASE_URL` names a database (the `demo`, `main` and `server` ones are ignored unless run with `-- --include-ignored`); CI's `local/postgres` gate sets it.

## Checks

`./.gatekeeper/run check` runs every gate (packs core, rust and ts), the same locally, in a lane and in CI. The
layers and bans live in `.drover/arch.toml`: no self-hosted runner in a workflow, no money word in the schema or the
code, no trade word in the core, the database crate or a migration. CI is `.github/workflows/ci.yml` alone, on
GitHub-hosted runners, with read-only permissions; a fork's pull request gets no secret.

## Releases

All packages share the workspace version in `Cargo.toml`, and a release is a tag, never a branch head. A merge into
`main` runs `.drover/pipelines/release.toml`, which tags that merge commit `v<version>` in the local forge unless the
tag exists (on a commit off `main` it fails, naming the tag and both shas); nothing tags `staging` or another branch.
The mirror push carries the tag to GitLab, whose tag-only `release` job in `.gitlab-ci.yml` publishes the four crates
to crates.io and `openworks-web` to npm, tokenless through trusted publishers for project `guyjrt/openworks`.
`local/publish` dry-runs both publishes on every pull request; `local/surface` fails a non-breaking version that drops
or changes a public item of the last release. There is no installer and no self-updater: users install from crates.io
or npm and verify the registries' integrity (crates.io checksums, npm integrity hashes plus provenance).

## Branch protection

On `main` and `staging`:

- Require a pull request before merging; no direct pushes, no force pushes, no deletions.
- Require status checks to pass, with `gates / done` as the required check, and the branch up to date.
- Apply the rules to administrators too.

## License

Apache-2.0
