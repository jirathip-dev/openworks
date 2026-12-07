# ADR: phone apps are entries in the library, with one sign-in cookie

## Summary

Decision: A phone app is one entry in a list the library holds: a path, a name, three icons and the screen it opens. From that entry the library writes the app's manifest and answers its icons; the app's page is the web bundle's own page with that app's manifest, icon and opening screen added to it, so each app installs by itself. Sign-in moves into one cookie for the whole domain, set at sign-in and cleared at sign-out, so the main web and every app share it. A host adds its own app the same way; a path a route or another app already uses stops the start, naming both.
Slices: one PR, five commits, each green: (1) the app list in the library with the core's three apps, (2) the server answers them, (3) the one sign-in cookie, (4) the web package opens an app at its screen, (5) the README rows and the gate lines.
Open questions: two. (1) On an iPhone an app installed before signing in has to sign in by itself, and signing out elsewhere does not end that one. Should sign-out end every sign-in of the person, other devices included? My default is no: it ends the one sign-in, as today. (2) Who draws the nine icons? My default: impl commits a plain glyph on the theme's accent per app, and a design round redraws them later.

## Question

The server answers one web bundle: any read that is not a file gets the one `index.html`. Three things are asked: separate installable apps at `/site`, `/reports` and `/delivery`, one sign-in for all of them, and a host's own apps beside them. Three facts of the code shape the answer:

- The repo ships no page and no script for the browser. The bundle is a folder the deployer supplies; all the server knows is that it holds `index.html`. `openworks-web` is a library with `mount()`.
- Nothing in the repo says where a browser keeps the token. `POST /auth/sign-in` answers it as JSON and every call sends it as a bearer.
- A host embeds the library and brings its own transport; the standalone server is one transport among them.

So: who owns the list of apps, where does an app's page come from, and where does the sign-in live?

## Options

**Who owns the list**

1. The server. Small, but a host that embeds the library gets nothing, and the clash with the routes cannot be checked where the routes are.
2. The library, beside the mounts. `build()` already refuses a duplicate route; it refuses a clashing app in the same place, and any transport asks it what a read under an app's path gets.

**Where an app's page comes from**

1. A folder per app in the bundle (`<bundle>/site/index.html`). The core cannot ship it, because the repo builds no bundle, and a deployer would build the same page three times.
2. The page's text in the entry. A host could do it; the core has no script to point its page at.
3. A page the library writes, loading a script by a fixed name. That invents a rule for the bundle that nothing here can test.
4. The bundle's own `index.html` with the app's tags added to its head: the manifest link, the touch icon and the screen to open. It asks nothing new of the bundle, and the server already rewrites pages this way for the demo banner.

**Where the sign-in lives**

1. The browser's local storage under one key, sent as a bearer. Shared by every path of the domain in one browser, but an app installed on an iPhone starts with empty storage, so each app asks again.
2. One cookie for the whole domain. Shared the same way, and iOS 17.2 and later copies the browser's cookies into an app when it is installed, so an app installed after signing in is signed in. The cookie can be hidden from scripts. It needs a guard against requests forged from other sites.
3. A token per app, tied together on the server. Nothing on a phone identifies the device across apps, so there is nothing to tie them by.

## Decision

**The library owns the list.** `App` (path, name, short name, icons, entry) lives in the core beside `Mount`; a host adds one with `Builder::app` or in a `Pack`. The core's three sit one file each in `crates/openworks/src/apps/`, collected by the build script like the areas. `build()` refuses an app whose path is not `/` and one segment of `a-z`, `0-9` and `-`, or whose path is another app's or the first segment of any mounted route, the core's or a pack's; the refusal carries the path, the app's name and what holds the path.

**The library answers an app's files, the transport draws its page.** `Openworks::app(path)` answers the manifest and the three icons itself. For any other path under the app it answers the tags for the page's head, and the transport puts them in its own page; the standalone server uses the bundle's `index.html`. The tags go first in the head, so the app's manifest wins over one the bundle may link. `/site` moves to `/site/`.

**An app's address ends in a slash.** `start_url`, `scope` and `id` are `/site/`. A scope matches by prefix, and `/site` would also claim `/sites`, which is a route prefix today.

**`entry` is the screen the app opens.** The page carries it in a meta tag and `mount()` opens it when the address names no screen. Site opens Today, Reports opens the daily report, Delivery opens Today until #303 brings its screens.

**The standalone server keeps the sign-in in one cookie.** Sign-in still answers the token as JSON and also sets it as a cookie on path `/`, hidden from scripts, sent over HTTPS only and never on a request from another site. A request is signed by its bearer, else by the cookie when the request's `Origin` is absent or is the server's own. Sign-out deletes the token's row, as today, and clears the cookie; every copy of the token, in every app, stops working at once. Assistant tokens stay bearer only.

## Consequences

- Each app installs by itself: three manifests with three ids and three scopes, none inside another. The main web gets no manifest.
- No service worker. Chrome on Android has installed without one since version 108 and iOS never asked for one; the apps do not work offline.
- The bundle's `index.html` must name its files from the root (`/assets/app.js`), because the same page is answered under `/site/`. A relative name would be asked for under the app's path and get the page back.
- Every app shows the default screens with the full menu, opened at its own screen. What each app shows and hides belongs to the issues that bring its screens (#303, #305), not to this one.
- Cookie sign-in opens the server to forged requests from other sites, which a bearer never was. Two guards close it: the cookie is `SameSite=Strict`, and the server ignores it on a request whose `Origin` is not its own. A script on the page can no longer read the token.
- iPhone limits no design here removes: each installed app has its own storage. An app installed after signing in the browser (iOS 17.2 and later) carries the same token, so signing out anywhere ends it everywhere. An app installed before signing in, or on an older iOS, signs in by itself and holds its own token: open question 1.
- For a host that embeds the library the sign-in is the host's own (`Host::who`): the library reads no cookie, and the cookie is the standalone server's alone. How a host hands its session to the web client is #313's to decide.
- A transport decides which reads it hands to `Openworks::app`. The server's own routes come first; a test keeps them from sitting under an app's path.
- `Pack` and `Answer` gain a field and `Refused` two variants. A host that writes `Pack { … }` in full adds `apps`, and one that matches `Refused` in full adds two arms. The surface gate passes without a version change, since nothing the last release has is dropped.
- The README is at its 80-line cap: the sign-in row and the last row of its request table are reworded in place.

## Sources

The phone behaviour above was read, not tried on a device; the verify stage confirms it.

- iOS keeps each Home Screen app's storage apart and copies cookies once at install from 17.2: [progressivewebapps.com, iOS and iPadOS](https://progressivewebapps.com/platforms/ios-safari/), [firt.dev, iOS 14](https://firt.dev/ios-14/). No Apple page was found that states the copy; treat the version as likely, not certain.
- Chrome installs without a service worker from 108 on Android, and tells apps of one origin apart by manifest id: [openpwa.net, installability criteria](https://openpwa.net/reference/installation/installability-criteria/), [progressivewebapps.com, installability](https://progressivewebapps.com/fundamentals/installability/).

## `arch.toml` and gate lines

No hot file is converted. The PR adds one collected folder to `.drover/arch.toml`:

```toml
[[collect]]
dir = "crates/openworks/src/apps"
glob = "*"
```

and appends `crates/openworks/src/apps/*.rs` to the `run` line of `.gatekeeper/gates/fmt.toml`, since `cargo fmt` does not reach a collected folder.
