import type { Action, Answer } from "@jirathip-dev/blocks";
import { local, mount as draw, type Layout, type Local } from "@jirathip-dev/blocks/shell";
import { approvals, kinds, type Approvals } from "./approvals.ts";
import { orders, which, type Orders } from "./orders.ts";
import { destinations, filler, frame, type Destination, type Screen, type Shell, type Slots } from "./shell.ts";
import { projects, type Projects } from "./projects.ts";
import { theme } from "./theme.ts";
import { crew, type Crews } from "./crew.ts";
import { quiet, today, type Today } from "./today.ts";

export type Data = {
  today?: () => Today | Promise<Today>;
  orders?: (picked: string | null) => Orders | Promise<Orders>;
  approvals?: () => Approvals | Promise<Approvals>;
};

export type Openworks = {
  shell?: () => Shell | Promise<Shell>;
  screens?: Partial<Record<Destination, Screen>>;
  slots?: Slots;
  data?: Data;
  act?: (a: Action, path: string) => Answer | Promise<Answer>;
  read?: { projects?: (picked: string | null) => Projects | Promise<Projects>; crew?: () => Crews | Promise<Crews> };
};

export type Mount = Openworks & { root: HTMLElement };

type Place = { at: Destination; path: string; picked: string | null; which: string | null };

const place = (path: string): Place => {
  const url = new URL(path.replace(/^#/, "/"), "o:/");
  const [at, picked = null] = url.pathname.split("/").filter(Boolean);
  return { at: destinations.find((d) => d.id === at)?.id ?? "today", path: url.pathname, picked, which: url.searchParams.get("which") };
};

const one = <T extends string>(options: readonly T[], value: string | null, or: T): T => options.find((o) => o === value) ?? or;

const own: readonly Destination[] = ["today", "orders", "approvals"];

const blank: Screen = () => ({ blocks: [] });

const builtIn = (o: Openworks, shell: Shell, p: Place): Partial<Record<Destination, Screen>> => ({
  today: async (fill) => today((await o.data?.today?.()) ?? quiet, shell.org === null, fill),
  orders: async (fill) => orders((await o.data?.orders?.(p.picked)) ?? { orders: [], picked: null }, one(which, p.which, "open"), fill),
  approvals: async () => approvals((await o.data?.approvals?.()) ?? { waiting: [], decided: [] }, one(kinds, p.which, "all")),
  projects: projects(o.read?.projects),
  crew: crew(o.read?.crew),
});

export const openworks = (o: Openworks): Local => ({
  screen: async (path) => {
    const p = place(path);
    const shell = (await o.shell?.()) ?? { org: null, waiting: 0 };
    const page = await (o.screens?.[p.at] ?? builtIn(o, shell, p)[p.at] ?? blank)(filler(o.slots ?? {}), p.picked);
    return frame(p.at, shell, page);
  },
  act: (a, path) => {
    const p = place(path);
    if (o.screens?.[p.at] || !own.includes(p.at)) return o.act?.(a, path) ?? {};
    if (a.action === "which") return { open: `${p.path}?which=${String([a.values?.["which"]].flat()[0])}` };
    if (a.action === "open-setup") return { open: "/setup" };
    return o.act?.(a, path) ?? {};
  },
});

const inline = { compact: "inline", wide: "inline" } as const;

const layout = (at: Destination): Layout => ({
  format: 1,
  root: { type: "nav", id: "root", place: inline, transition: "none", slots: { main: [{ type: "screen", id: "main", source: "openworks", path: `/${at}`, place: inline, transition: "none" }] } },
});

export function mount(o: Mount): { close(): void } {
  const look = Object.assign(document.createElement("style"), { textContent: `${theme()}\nhtml{color:var(--fg)}.b-tabs{display:none}` });
  const page = draw({ root: o.root, layout: layout(place(location.hash).at), sources: { openworks: local(openworks(o)) } });
  document.head.append(look);
  const go = () => page.layout(layout(place(location.hash).at));
  addEventListener("hashchange", go);
  return {
    close() {
      removeEventListener("hashchange", go);
      page.close();
      look.remove();
    },
  };
}
