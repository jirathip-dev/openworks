# Shapes, paths and boundaries

The types every screen is written against, the five functions over them, the slot shapes, the paths openworks owns, the module boundaries and one statechart. Usage is in [`README.md`](README.md), the reasons in [`adr.md`](adr.md).

## What a screen file is written against

web/src/screen.ts. It replaces the three types #166 puts in that file (`At`, `Drawn`, `Built<Read>`); the folder, the generated list and the frozen `web/src/index.ts` stay as #166 decided.

```ts
import type { Action, Toast } from "@jirathip-dev/blocks";
import type { Destination, Fill, Page, Shell } from "./shell.ts";

/// A call to an operation as it leaves the browser: the router's Request without its credential.
export type Call = { path: string; body: string; key?: string };

/// The router's Response.
export type Reply = { status: number; body: string };

/// The one way out of the package. Whoever writes it adds the credential and the address.
export type Send = (call: Call) => Promise<Reply>;

/// A reply that is not a 2xx. 401 means signed out: the host's sign-in, or the standalone page's.
export class Refusal extends Error {
  readonly status: number;
  readonly body: string;
}

/// Where a path points: its destination, the parts after it, the first of them, and the `which` filter.
export type At = { at: Destination; path: string; rest: string[]; picked: string | null; which: string | null };

/// What a page is drawn with: the place, the shell and the slots' filler.
export type Drawn = At & { shell: Shell; fill: Fill };

/// What an action did, told to whoever owns the router and the cache.
export type Done = { open?: string; toast?: Toast; changed?: true };

/// One default screen. `Data` is plain JSON: it can be cached, compared and sent between server and browser.
export type Entry<Data> = {
  none: Data;
  load: (send: Send, at: At) => Promise<Data>;
  page: (data: Data, at: Drawn) => Page;
  act?: (a: Action, data: Data, at: At, send: Send) => Promise<Done | undefined>;
};
```

- `page` is pure and synchronous: the same data and place give the same page, with the same ids. That is what lets a redraw keep its focus.
- `load` holds nothing between calls and reaches the server only through `send`.
- `act` answers the actions its screen owns and returns `undefined` for any other, which then goes to the host. A navigation answers `open`; a write answers `changed`. openworks' own action names hold no dot; a pack's are `<its key>.<name>`, as its approval kinds and prints already are.
- `Entry` is #166's `Built<Read>` under another name: a host file imports Blocks' `Built` beside it.

A screen file, whole (the builder below `page` is today's code):

```ts
export type Order = { no: string; job: string; site: string; crew: string | null; due: string; status: OrderStatus };
export type Orders = { orders: Order[]; picked: Picked | null };

export const screen: Entry<Orders> = {
  none: { orders: [], picked: null },
  load: async (send, at) => ({ orders: await jobOrders.list(send), picked: at.picked ? await jobOrders.get(send, at.picked) : null }),
  page: (data, at) => orders(data, one(which, at.which, "open"), at.fill),
  act: async (a, _, at) => filtered(a, at),
};
```

## The five functions

web/src/draw.ts, exported from `openworks-web`. They find a screen by `at.at` in the generated list and name none.

```ts
import type { Action, Built } from "@jirathip-dev/blocks";

type Screens = typeof import("./screens.ts");
type DataOf<K extends keyof Screens> = Screens[K]["screen"] extends Entry<infer Data> ? Data : never;

/// Everything one screen at one place is drawn from: the cacheable unit. `view.at.at` narrows `data` to its screen's type.
export type View = { [K in keyof Screens]: { at: At & { at: K }; shell: Shell; data: DataOf<K> } }[keyof Screens];

/// The place a path points at; null when openworks owns no such path.
export const place: (path: string) => At | null;

/// The cache key of a place's view; with no place, the prefix of every openworks key.
export const key: (at?: At) => readonly string[];

/// Loads the shell and the place's data. No cache, no retry: those are the caller's.
export const load: (send: Send, at: At) => Promise<View>;

/// Builds the screen, checked as Blocks' `built()` checks it. With `rail`, the sidebar is drawn and its links are `rail(destination)`.
export const screen: (view: View, o?: { slots?: Slots; rail?: (to: Destination) => string }) => Built;

/// Answers an action on a drawn view; undefined when it is not openworks' own.
export const act: (send: Send, view: View, a: Action) => Promise<Done | undefined>;
```

Also from `openworks-web`: `destinations`, `look` (the light and dark pair that passed Blocks' gate), `Refusal`, the types above, each screen's types under its name (`orders.Order`, as #166 decided), and the slot types below.

## Slots

Unchanged data, one shape for both callers.

```ts
export type SlotName = "pack-today" | "pack-site" | "pack-job" | "pack-crew" | "pack-report" | "pack-order";
export type Filler = { pack: string; blocks: Block[] };
export type Slots = Partial<Record<SlotName, Filler[]>>;
```

| | React host | `mount()` |
|---|---|---|
| Add to a default screen | `screen(view, { slots })`, computed while rendering | `slots`: the same data, or `(at: At) => Slots \| Promise<Slots>` |
| Replace a destination | its own route for that path | `screens: { crew: (at: Drawn) => Page \| Promise<Page> }` |
| A slot's actions | reach `onAction`; `act` returns `undefined`; the host answers | reach `Mount.act` the same way |

A flag on a row, a card or a tab is a new slot name where a default screen leaves the place for it. None is added here.

## `mount()`

web/src/mount.ts, the entry `openworks-web/mount`. It is the five functions plus a hash router, the rail and Blocks' HTML shell.

```ts
export type Reads = { [K in keyof Screens]?: (at: At) => DataOf<K> | Promise<DataOf<K>> };

export type Mount = {
  root: HTMLElement;
  send?: Send;
  read?: Reads;
  shell?: () => Shell | Promise<Shell>;
  screens?: Partial<Record<Destination, (at: Drawn) => Page | Promise<Page>>>;
  slots?: Slots | ((at: At) => Slots | Promise<Slots>);
  act?: (a: Action, path: string) => Answer | Promise<Answer>;
};

export function mount(o: Mount): { close(): void };
```

A destination's data is `read[destination]` called with `at` when the host gave one, else `load(send, at)`, else the entry's `none`. An unknown path opens Today, as now. `openworks()` is no longer exported: the five functions are what it was.

## The paths openworks owns

Every path under these eight heads. A host mounts them under any prefix; inside a screen a path is always written from the head (`/orders/JO-12`), never with the host's prefix.

| Destination | Paths | Query |
|---|---|---|
| `today` | `/today` | |
| `planner` | `/planner`, `/planner/month`, `/planner/month/<day>`, `/planner/table`, `/planner/new`, `/planner/job/<job>` | |
| `projects` | `/projects`, `/projects/<project>` | |
| `orders` | `/orders`, `/orders/<number>` | `which`: open, draft, done, all |
| `reports` | `/reports` | |
| `approvals` | `/approvals` | `which`: all, reports, orders |
| `crew` | `/crew` | |
| `setup` | `/setup` | |

Three rules, each with its test in slice 1:

- **A screen navigates only by a tap's `open` or an action's `Done.open`.** No block but the rail carries an `href` to an openworks path, so in a React host every move goes through `onOpen` or `onAction` and the host's router.
- **Every `open` a default screen writes is a place.** Today five are not: `/jobs/<id>`, `/sites/<id>`, `/crews/<id>` and `/equipment/<tag>` fall through to Today, and `/reports/new?job=` loses its job. The test lists exactly these five, each against the issue that gives it a home.
- **`key(at)` is the whole place.** `["openworks", ...path parts, which]`. Two places never share a cache entry, so no screen can get the key wrong; `key()` is `["openworks"]`.

## Which module may call which

```
a React host ──▶ openworks-web ──▶ @jirathip-dev/blocks (core)        the host also imports blocks/react
a pack's web ──▶ openworks-web (types only)
openworks-web/mount ──▶ openworks-web ──▶ @jirathip-dev/blocks (core)
                    └─▶ @jirathip-dev/blocks/shell
```

| Module | May import | Never | Held by |
|---|---|---|---|
| web/src/screens/, one screen | `screen.ts`, `web/src/shell.ts`, the client folder, Blocks' core | another screen, `web/src/mount.ts`, the DOM, `fetch` | bans; the node tests run with no DOM |
| web/src/client/ | `screen.ts` | `fetch`, storage, a screen | ban |
| web/src/draw.ts | the generated list, `screen.ts`, `web/src/shell.ts`, Blocks' core | Blocks' shell, the URL | bans |
| `web/src/mount.ts` | `draw.ts`, `web/src/theme.ts`, Blocks' shell | a screen by name | #166's size cap of 100 lines |
| anything under `web`, a pack's web folder | | React, a router, a query library | bans; the `package.json` has neither |
| the example host | `openworks-web`, Blocks' core and React adapter, React, TanStack, the example pack's web file | `openworks-web/mount`, a file under `web/src` by path | ban; the package's `exports` |

## One screen in a React host

The only state openworks' functions take part in. The router holds the place and the query layer the data; openworks holds neither. Sign-in has no state here: `send` is signed in or it answers 401.

```mermaid
stateDiagram-v2
    [*] --> loading: the route matches and place(path) is a place
    [*] --> not_found: place(path) is null (the host's 404)
    loading --> drawn: load resolved (the host's cache holds the view)
    loading --> signed_out: load threw Refusal 401 (the host's sign-in)
    loading --> failed: load threw anything else (the host's error view)
    drawn --> loading: open, to a place not in the cache
    drawn --> drawn: open, to a place in the cache
    drawn --> acting: an action reaches act()
    acting --> drawn: Done without changed, or undefined and the host answered
    acting --> refreshing: Done with changed (the host invalidates key())
    refreshing --> drawn: load resolved
    note right of loading: coming from drawn, the old screen stays up until the new view is in
    note right of refreshing: the same BlocksView takes the next screen, so focus and typed text stay
```

The host's one duty for the redraw: keep the `BlocksView` mounted from `drawn` through `refreshing` and through `loading` on the same route. A router loader that fills the cache before the component reads it does that; the spike in [`README.md`](README.md) measured it.
