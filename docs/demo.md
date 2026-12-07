# The public demo

`DEMO_MODE=1 openworks-server serve` runs the public demo (#114), on a database the demo seed marked.

## Sandbox orgs

`POST /auth/demo` with `{"email"}` is "Try it": it adds a sandbox org, seeds it with the sample company and makes the
visitor its owner, then answers `{"token", "org"}`. Every sandbox gets the same fictional company, "Sample Builders
Co., Ltd.": five stages, two crews of three workers, three clients with a site each, five projects, four jobs (two
open, one finished, one proposed) with their tasks, and a daily report every Monday and Thursday of the open jobs with
hours and progress, submitted, and approved once a week old. Its three months of work end on the day the sandbox is
made. It is in English and holds no amount of money (openworks holds none; the company works in THB). Every query is
scoped to the caller's org, so a sandbox is the visitor's alone. `{"email", "org"}` signs a member back in to a
sandbox.

At `DEMO_MAX_ORGS` orgs (`200`) "Try it" answers a "demo is full" page (503) and adds none. One seeded org takes
about 190 KB of the database, so 200 of them take about 40 MB.

## Commands

- `openworks-server demo-seed <owner email>` seeds a local database in one command: it migrates, marks the database
  as the demo's and adds one sandbox for that email; it prints the org's id.
- `openworks-server demo-reset` wipes every org, member and sign-in and marks the database again, in one transaction.
  It refuses a database the demo seed never marked.

## Deploys

The preview (each new staging head) and the demo (each new main head, the hero's "Try it") run on Cloudflare
Containers, and the demo resets every night: see [deploy.md](deploy.md).

## The hero site

`cargo run -p openworks-site --bin site -- public` writes the static hero page (no JS) into `public/`: a Blocks screen
(`crates/openworks-site/hero.json`) drawn by `blocks::site::page` in openworks' colours, with the screenshots beside it.
It refuses a page the Blocks guard flags. On `main` pipelines the `pages` job in `.gitlab-ci.yml` builds it, runs the
Blocks guard's render probes on it at 390 and 1440, and publishes `public/` as GitLab Pages at
<https://guyjrt.gitlab.io/openworks/>.

The screenshots in `crates/openworks-site/shots/` are the demo seed's sample company drawn by the web package's own
screens. To capture them again, seed and serve a local demo, then run the capture script with a blocks checkout at the
`v2.2` tag (the `@jirathip-dev/blocks` version `web` pins), with its web packages installed (`npm ci` in its `web` folder):

```sh
npm ci
openworks-server demo-seed owner@example.com
DEMO_MODE=1 OPENWORKS_ADDRESS=127.0.0.1:8080 openworks-server serve &
OPENWORKS_URL=http://127.0.0.1:8080 BLOCKS=<blocks checkout> node crates/openworks-site/shots.mjs
```

It signs in through "Try it", reads the sandbox's projects, clients, jobs, crews and people over the API, draws the
Projects and Crew screens with the web package, and shoots them at 1440 with Blocks' WebKit harness.
