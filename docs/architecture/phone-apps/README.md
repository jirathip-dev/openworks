# Phone apps as paths on one domain

## Summary

Decision: A phone app is one entry in a list the library holds: a path, a name, three icons and the screen it opens. From that entry the library writes the app's manifest and answers its icons; the app's page is the web bundle's own page with that app's manifest, icon and opening screen added to it, so each app installs by itself. Sign-in moves into one cookie for the whole domain, set at sign-in and cleared at sign-out, so the main web and every app share it. A host adds its own app the same way; a path a route or another app already uses stops the start, naming both.
Slices: one PR, five commits, each green: (1) the app list in the library with the core's three apps, (2) the server answers them, (3) the one sign-in cookie, (4) the web package opens an app at its screen, (5) the README rows and the gate lines.
Open questions: two. (1) On an iPhone an app installed before signing in has to sign in by itself, and signing out elsewhere does not end that one. Should sign-out end every sign-in of the person, other devices included? My default is no: it ends the one sign-in, as today. (2) Who draws the nine icons? My default: impl commits a plain glyph on the theme's accent per app, and a design round redraws them later.

## Files here

- [`adr.md`](adr.md): the question, the options, the decision, its consequences, the `arch.toml` lines.
- [`shapes.md`](shapes.md): the types, the manifest, the page's head, the cookie, which request gets what, which module may call which, the sign-in statechart.

## How the code reads afterwards

A core app is one new file and its three icons; no shared file changes.

```rust
use openworks_core::{App, Icons};

pub(crate) const APP: App = App {
    path: "/reports",
    name: "openworks Reports",
    short_name: "Reports",
    icons: Icons {
        small: include_bytes!("reports-192.png"),
        large: include_bytes!("reports-512.png"),
        maskable: include_bytes!("reports-maskable.png"),
    },
    entry: "reports",
};
```

A host registers its own app as it adds a mount, or brings it in a pack:

```rust
let openworks = Openworks::new(host).app(YARD).pack(pack).build()?;
```

A path in use stops the start and names both:

```rust
let refused = Openworks::new(host).app(App { path: "/today", ..YARD }).build();

assert_eq!(
    refused.err(),
    Some(Refused::AppClash {
        path: "/today".to_owned(),
        app: "Yard".to_owned(),
        with: "the routes under /today".to_owned(),
    })
);
```

Any transport answers an app's requests with one call. The standalone server's reads:

```rust
("GET" | "HEAD", path) => match self.openworks.app(path) {
    Some(Served::File { kind, body }) => Answer::file(kind, body),
    Some(Served::Page { head }) => web::page(&self.web, &head),
    Some(Served::Moved(to)) => Answer::moved(&to),
    None => web::file(&self.web, path),
},
```

Every call site that read the bearer token reads the credential: the bearer, else the sign-in cookie.

```rust
Gate::Signed | Gate::Person => self.store.who(session::credential(asked)),
```

The sign-in test drives the server the way two installed apps would:

```rust
let signed = ask(&server, "POST", "/auth/demo", "", &json!({"org": org, "email": "lead@o.test"}).to_string());
let cookie = cookie_of(&signed);

assert!(set_cookie(&signed).contains("Path=/;"));
assert_eq!(from(&server, "/site/", &cookie, "/today/get").status, 200);
assert_eq!(from(&server, "/reports/", &cookie, "/today/get").status, 200);

from(&server, "/reports/", &cookie, "/auth/sign-out");

assert_eq!(from(&server, "/site/", &cookie, "/today/get").status, 401);
```

The web package opens an app at its screen when the address names none:

```ts
const go = () => page.layout(layout(place(first(location.hash, entry())).path));
```

## Layout

```
crates/openworks-core/src/app.rs        App, Icons; Pack gains `apps`
crates/openworks/
  build.rs                              also collects src/apps/*.rs: `mod apps { mod site; … }` and APPS
  src/apps/site.rs  reports.rs  delivery.rs     one `APP` each
  src/apps/<app>-192.png  -512.png  -maskable.png
  src/router/apps.rs                    the path rule, the clash check, the manifest, the head, `Served`
  tests/apps.rs                         a host app answered with its manifest, each clash refused
crates/openworks-server/
  src/session.rs                        the cookie: set, clear, read from a same-origin request
  src/web.rs                            `page`: the bundle's index.html with an app's head
  src/http.rs                           `Answer` gains headers; 308
  tests/apps.rs                         each manifest, the fallback page, the sign-in shared by two apps
web/src/entry.ts  web/test/entry.test.ts    the screen an app opens
```

## Slices

One PR. Each commit builds and passes the suite.

1. **The app list.** `App` and `Icons` in the core, `Pack.apps`, `Builder::app`, the collected `src/apps/` folder with the three apps and their icons, `router/apps.rs`, `Openworks::apps()` and `Openworks::app(path)`, `Refused::AppPath` and `Refused::AppClash`, `tests/apps.rs`.
2. **The server answers them.** `Answer.headers`, `Answer::file`, `Answer::moved`, `web::page`, the read arm above, the demo banner on app pages too. Tests: each core manifest's fields and scope, an unknown file under `/site/` gets the site app's page and not the main one, no route of the server's own sits under an app's path.
3. **One sign-in.** `session.rs`; sign-in and the demo sign-in set the cookie, sign-out clears it; the five `bearer()` call sites read `session::credential`. Tests: the sketch above, and a cookie sent with another origin is refused.
4. **The web package.** `entry.ts`, the two-line change in `mount.ts`, its node test.
5. **Docs and gates.** The two README rows edited in place (the file is at its 80-line cap), the fmt gate's command and the `arch.toml` lines that end [`adr.md`](adr.md).

## What was run

| Run | Result |
|---|---|
| `drover arch-check` in a scratch copy with a PNG under `crates/openworks/src/apps/` whose bytes spell banned words | ok, 0 violations: icons can sit beside their app's file |
| the same with a text file holding `cost` in that folder | FAIL on the line: the ban still covers the folder |

Read, not run: `.gatekeeper/surface.py` fails only on items the last release has and the head lacks, so the new field on `Pack` and `Answer` and the new `Refused` variants need no version change. Not run: any of the product code, and no phone was used; the install and sign-in behaviour of iOS and Android in [`adr.md`](adr.md) comes from the sources it lists, for the verify stage to confirm on real devices.
