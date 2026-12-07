# React host: a host draws openworks' screens in its own routes (#313)

## Summary

Decision: Screens stay built in the browser. The web package gives a host five plain functions (which screen a path is, load its data, build the screen, answer its actions, name its cache entry); `mount()` and a React host both call them, so no screen exists twice. The host brings its own fetch (so its sign-in is the only one), its own router and its own cache.
Slices: five follow-up PRs: (1) one shape for every screen and the five functions, (2) the package's two entry points and the bans that keep React out, (3) the fetch seam with the Job orders loader, (4) the Today loader, (5) the example host with its CI test.
Open questions: none; the owner answered both yes (amendment 2026-12-07). (a) The example host takes React, React DOM, TanStack Router and Query and a DOM for node tests as dev-only tools of `examples/react-host`; 25 lockfile packages, never in the published package. (b) Blocks' React adapter still draws `lines`, `heat` and `chart` as a fallback; a Blocks issue to draw them natively is filed after Blocks' chart merge. Slice 5 pins the Blocks release that ships it, and only then takes the daily report's crew lines off the example's fallback list.

## Files here

- [`adr.md`](adr.md): the question, what the code says today, the options (a div per route, React components, screens as data, server mode), the decision, its consequences, the follow-up issues, the `arch.toml` lines.
- [`shapes.md`](shapes.md): the types, the paths openworks owns, which module may call which, one statechart.

## How a React host reads

One route under the host's own prefix draws every destination. The host's query layer holds the data; the router holds the place.

```tsx
import { queryOptions, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { createRoute, notFound, redirect, useLocation } from "@tanstack/react-router";
import { BlocksView } from "@jirathip-dev/blocks/react";
import { act, key, load, look, place, Refusal, screen, type At, type Send } from "openworks-web";

const send: Send = async (call) => {
  const headers = call.key ? { "idempotency-key": call.key } : undefined;
  const r = await fetch(`/api/works${call.path}`, { method: "POST", body: call.body, credentials: "include", headers });
  return { status: r.status, body: await r.text() };
};

const view = (at: At) => queryOptions({ queryKey: key(at), queryFn: () => load(send, at) });
const inside = (l: { pathname: string; searchStr: string }) => place(l.pathname.slice("/works".length) + l.searchStr);

export const works = createRoute({
  getParentRoute: () => root,
  path: "works/$",
  loaderDeps: ({ search }) => search,
  loader: async ({ context, location }) => {
    const at = inside(location);
    if (!at) throw notFound();
    return context.queries.ensureQueryData(view(at)).catch((e) => {
      if (e instanceof Refusal && e.status === 401) throw redirect({ to: "/sign-in" });
      throw e;
    });
  },
  component: Works,
});

function Works() {
  const at = inside(useLocation())!;
  const shown = useSuspenseQuery(view(at)).data;
  const permits = useSuspenseQuery(permitsOf(at)).data;
  const navigate = works.useNavigate();
  const queries = useQueryClient();
  const go = (path: string) => navigate({ to: `/works${path}` });
  return (
    <BlocksView
      screen={screen(shown, { slots: { "pack-order": [{ pack: "Example pack", blocks: permits }] } })}
      look={look}
      onOpen={(to) => "open" in to && go(to.open)}
      onAction={async (a) => {
        const done = (await act(send, shown, a)) ?? (await mine(a));
        if (done.changed) await queries.invalidateQueries({ queryKey: key() });
        if (done.open) go(done.open);
      }}
    />
  );
}
```

`permitsOf` is the host's own query and `mine` its own actions; everything else is the package's.

- **Its own screen for one destination** is its own route: `path: "works/crew"` with the host's component ranks above the splat. A tap that opens `/crew` on any other screen still arrives through `onOpen` and lands there.
- **Its menu** is its own links, drawn from `destinations` (id, label, icon); `shown.shell.waiting` is the Approvals count. An embedded screen carries no rail.
- **Its panel in a default screen** is a slot filled while rendering, from its own queries: the `slots` line above.
- **Its sign-in** is the only one: `send` is the host's fetch, and a 401 is the host's redirect.

## How `mount()` reads

A standalone install, a plain-HTML host, and a host with its own data, in that order. The second and third are what `mount()` does today.

```ts
import { mount } from "openworks-web/mount";

mount({ root, send });

mount({ root, send, screens: { crew: ours }, slots: (at) => ({ "pack-order": [{ pack: "Example pack", blocks: permits(at.picked) }] }) });

mount({ root, read: { today: () => ourToday() }, act: ourActions });
```

`slots` is the same data a React host passes; here it may also be a function of the place, because `mount()` has no render pass in which to compute it.

## Layout

```
web/src/screen.ts               what a screen file is written against: Send, At, View, Done, Entry
web/src/screens/<destination>.ts  one screen: its data types, none, load, page, act   (the folder is #166's)
web/src/client/<area>.ts        typed calls over Send, one file per area of the router
web/src/draw.ts                 place, key, load, screen, act: the five functions, naming no screen
web/src/index.ts                the entry "openworks-web": no DOM, no React, no router
web/src/mount.ts                the entry "openworks-web/mount": the hash router, the rail, Blocks' HTML shell
packs/example/web/today.ts      the example pack's filler for the pack-today slot
examples/react-host/            private, never published
  src/send.ts                   the host's fetch with its session header
  src/works.ts                  the route above, in plain .ts over createElement: node runs it with no bundler
  src/app.ts                    the router: /sign-in, /works/$, a menu from destinations
  test/host.test.ts             a canned server and the five cases of adr.md
.gatekeeper/gates/react-host.toml
```

## Slices

Each is one PR and builds on the one before; the issues are worded in [`adr.md`](adr.md).

1. **One entry shape.** `Entry`, `View`, `Done`; every screen's `page` becomes a pure function of its data; the five functions; `mount()` calls them. Lands after #166's web slice, which makes the folder.
2. **Two entry points.** `exports` for `openworks-web` and `openworks-web/mount`, built by `tsc` at pack time; Blocks becomes a peer; the bans.
3. **The fetch seam.** `Send`, `Refusal`, the client folder, Job orders' `load`.
4. **Today's loader**, and the shell's (organisation name, Approvals count).
5. **The example host** and its gate, with the example pack's slot.

## What was run

In a scratch folder outside the repo, with `@jirathip-dev/blocks` 2.2.0 (the pin), React 19.3.1, TanStack Router 1.171.0 and Query 5.108.6, happy-dom 21.0.4, node 24, and this branch's screen files unchanged:

| Run | Result |
|---|---|
| `orders()` on 500 orders, 2,000 times in node | 0.025 ms a build; the screen is 90,655 bytes of JSON, the data it was built from 50,248 |
| `tree(screen, native)` with the React adapter's kinds, on the 22 approved design screens | 18 draw every block natively; 4 draw a fallback row: `lines#people` (report, empty and filled), `heat#month` (planner month, both), `chart#hours-days` (planner job) |
| `check()` on the screens `openworks()` builds today | Job orders and Projects each fault `twice`: the screen and its table share an id. The other four are clean |
| `BlocksView` drawing today's `orders()` page with a filled `pack-order` slot | 3 rows, no fallback, the slot's section drawn; a row tap arrives as `onOpen({ open: "/orders/JO-1" })`, a chip as the `which` action |
| the route above in miniature: a memory-history router, a query per place, a canned server | type "Job" in the table filter, send a write, invalidate: 3 rows become 4, the same input element, still focused, still "Job". The All chip moves the router to `?which=all`, a row tap to `/works/orders/JO-1`; the input survives both |
| the same under plain `node` | fails inside TanStack Router: under node's export condition it loads its server build. `node --conditions=browser` passes; slice 5's gate uses it |
| `tsc` 7.0.2 with `declaration` and `rewriteRelativeImportExtensions` on `web/src` | exit 0; node imports the built `index.js` |
| `npm pack -w web --dry-run` on this branch | 18 files: the `.ts` sources and tests, a `package.json` with no `exports` and no `main` |
| gzip of Blocks' three bundles | core 28 KB, React adapter 61 KB, HTML shell 78 KB |

Not run: the loaders (none exists), the example host as laid out above, `mount()` after slice 1.
