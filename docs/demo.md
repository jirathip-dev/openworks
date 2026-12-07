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

## Nightly reset on Fly

The reset runs as a scheduled machine of the demo app, with the app's secrets (`OPENWORKS_DATABASE_URL`):

```sh
fly machine run <the demo app's image> openworks-server demo-reset --schedule daily --app <demo app>
```

`fly machine list --app <demo app>` shows it; Fly starts it once a day and it exits when the reset is done.
