# Shapes, requests and boundaries

## The app, in the core

`crates/openworks-core/src/app.rs`, data only:

```rust
/// A phone app at a path of the host's domain: its names, its icons and the screen it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App {
    pub path: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub icons: Icons,
    pub entry: &'static str,
}

/// An app's icons as PNG files: 192 by 192, 512 by 512, and 512 by 512 drawn inside the maskable safe zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icons {
    pub small: &'static [u8],
    pub large: &'static [u8],
    pub maskable: &'static [u8],
}
```

`Pack` gains `pub apps: Vec<App>`.

The core's three:

| path | name | short name | entry |
|---|---|---|---|
| `/site` | openworks Site | Site | `today` |
| `/reports` | openworks Reports | Reports | `reports` |
| `/delivery` | openworks Delivery | Delivery | `today` |

## The library

`crates/openworks/src/router/apps.rs`, re-exported from the crate root:

```rust
/// What a read under an app's path gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Served {
    File { kind: &'static str, body: Vec<u8> },
    Page { head: String },
    Moved(String),
}

impl<H: Host> Builder<H> {
    /// Adds a phone app.
    pub fn app(self, app: App) -> Self;
}

impl<H: Host> Openworks<H> {
    /// Every phone app, the core's first.
    pub fn apps(&self) -> &[App];

    /// What a read of `path` gets, if it is under an app's path.
    pub fn app(&self, path: &str) -> Option<Served>;
}

pub enum Refused {
    DuplicatePath(String),
    Unscoped(Vec<&'static str>),
    AppPath { path: String, app: String },
    AppClash { path: String, app: String, with: String },
}
```

`build()` checks the apps after the routes:

| An app's path | Refusal |
|---|---|
| is not `/` and one segment of `a-z`, `0-9`, `-` | `AppPath` |
| is another app's path | `AppClash`, `with: "the app <its name>"` |
| is the first segment of a mounted route's prefix, whatever its reach | `AppClash`, `with: "the routes under <prefix>"` |

What the build script emits for `src/apps/*.rs`, inside a module so `reports` the app and `reports` the area do not meet:

```rust
mod apps {
    #[path = "<abs>/src/apps/site.rs"]
    pub(crate) mod site;
}

const APPS: &[openworks_core::App] = &[apps::delivery::APP, apps::reports::APP, apps::site::APP];
```

## What a read gets

`Openworks::app(path)`, for an app at `/site`:

| Path | Answer |
|---|---|
| `/site` | `Moved("/site/")` |
| `/site/manifest.webmanifest` | `File`, `application/manifest+json` |
| `/site/icon-192.png`, `/site/icon-512.png`, `/site/icon-maskable.png` | `File`, `image/png` |
| anything else under `/site/` | `Page` |
| `/sites`, `/`, any path under no app | `None` |

The standalone server's order for `GET` and `HEAD`: its own routes (`/auth/config`, `/openapi.json`, `/inbox`), then `Openworks::app`, then a file of the bundle, then the bundle's `index.html`. `Moved` is a 308 with `Location`. `Page` is the bundle's `index.html` with `head` put right after its `<head>` tag, else at the top; in the demo the banner goes on as on any page.

## The manifest

```json
{
  "id": "/site/",
  "name": "openworks Site",
  "short_name": "Site",
  "start_url": "/site/",
  "scope": "/site/",
  "display": "standalone",
  "icons": [
    { "src": "/site/icon-192.png", "sizes": "192x192", "type": "image/png", "purpose": "any" },
    { "src": "/site/icon-512.png", "sizes": "512x512", "type": "image/png", "purpose": "any" },
    { "src": "/site/icon-maskable.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable" }
  ]
}
```

## The page's head

```html
<link rel="manifest" href="/site/manifest.webmanifest">
<link rel="apple-touch-icon" href="/site/icon-192.png">
<meta name="apple-mobile-web-app-title" content="Site">
<meta name="openworks-entry" content="today">
```

Names are escaped for JSON in the manifest and for HTML in the head.

## The web package

`web/src/entry.ts`; `mount()` calls it where it reads `location.hash` today:

```ts
export const entry = (): string | null => document.querySelector<HTMLMetaElement>('meta[name="openworks-entry"]')?.content ?? null;

export const first = (hash: string, entry: string | null): string => hash || (entry ? `#${entry}` : "");
```

The menu's links are `#today` and the like, so moving between screens stays on the app's page and inside its scope. `index.ts` does not change.

## The server

`crates/openworks-server/src/http.rs`:

```rust
pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}
```

`Answer::text` and `Answer::json` leave `headers` empty; `Answer::file(kind, body)` and `Answer::moved(to)` are new; `write` sends the headers.

`crates/openworks-server/src/session.rs`:

```rust
/// The header that keeps a sign-in for every path of the domain.
pub(crate) fn keep(token: &str) -> (&'static str, String);

/// The header that ends it.
pub(crate) fn end() -> (&'static str, String);

/// The token that signs a request: its bearer, else the sign-in cookie of a request from this origin.
pub(crate) fn credential(asked: &Asked) -> &str;
```

| | Value |
|---|---|
| set at sign-in | `Set-Cookie: openworks=<token>; Path=/; Max-Age=2592000; HttpOnly; Secure; SameSite=Strict` |
| cleared at sign-out | `Set-Cookie: openworks=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict` |
| read | the bearer if the request has one; else the `openworks` cookie, only when `Origin` is absent or its host and port equal `Host` |

`Max-Age` is the token's lifetime, 30 days. `POST /auth/sign-in` and `POST /auth/demo` set the cookie beside the JSON they answer today; `POST /auth/tokens` does not, an assistant's token is a bearer only. No route and no setting is added, so `routes.rs` and `main.rs` do not change.

## Which module may call which

The layers do not change: core, then db, then app, then server; a pack over the core only.

| Module | Holds | May call |
|---|---|---|
| `openworks_core::app` | `App`, `Icons` | nothing |
| `openworks::apps::*` | one `APP` each | the core's types |
| `openworks::router::apps` | the path rule, the clash check, the manifest, the head, `Served` | the core's types, `router::json` |
| `openworks_server::server` | the order of a read, the cookie on sign-in and sign-out | `Openworks::app`, `web`, `session` |
| `openworks_server::web` | `page`, `file`, `banner` | `http` |
| `openworks_server::session` | the cookie's text and the same-origin rule | `http` |
| `web/src/entry.ts` | the entry meta and the first screen | the DOM; called by `mount.ts` only |

The library reads no cookie and no header: a credential reaches it as a string through `Request` and `Host::who`, as today. The server never builds a manifest or decides what is under an app's path.

## The sign-in, per browser or installed app

```mermaid
stateDiagram-v2
    [*] --> SignedOut
    SignedOut --> SignedIn: sign in on any page (token row added, cookie set on path /)
    SignedIn --> SignedOut: sign out on any page (token row deleted, cookie cleared)
    SignedIn --> SignedOut: 30 days pass (the row and the cookie both lapse)
    SignedIn --> SignedOut: the same token is signed out elsewhere (row deleted, next call answers 401)
    SignedIn --> SignedIn: iPhone, Add to Home Screen (the new app gets a copy of the cookie)
```

On Android and on a desktop every app and the main web are one browser, so one box of this chart. On an iPhone each installed app is its own box; boxes that hold the same token leave `SignedIn` together, because the server deletes the row they all point at.
