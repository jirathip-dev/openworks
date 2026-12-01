import type { Action, Answer } from "@jirathip-dev/blocks";
import { local, mount as draw, type Layout, type Local } from "@jirathip-dev/blocks/shell";
import { report, type DailyReport } from "./report.ts";
import { approvals, kinds, type Approvals } from "./approvals.ts";
import { orders, which, type Orders } from "./orders.ts";
import { asked, picked, planner, type Planning } from "./planner.ts";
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
  report?: () => DailyReport | Promise<DailyReport>;
  data?: Data;
  act?: (a: Action, path: string) => Answer | Promise<Answer>;
  read?: { projects?: (picked: string | null) => Projects | Promise<Projects>; crew?: () => Crews | Promise<Crews>; planner?: Planning };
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

const plans = (o: Openworks, p: Place): Planning | undefined => (p.at === "planner" && !o.screens?.planner ? o.read?.planner : undefined);

const rest = (p: Place) => asked(p.path.split("/").filter(Boolean).slice(1));

const steer = async (plan: Planning, a: Action, p: Place): Promise<Answer | undefined> => {
  const values = a.values ?? {};
  if (a.action === "new-job") return { open: "/planner/new" };
  if (a.action === "view") {
    const view = [values["view"]].flat()[0];
    if (view === "timeline") return { open: "/planner" };
    if (view === "month" || view === "table") return { open: `/planner/${view}` };
    return {};
  }
  if (a.action === "pick-day") {
    const ask = rest(p);
    const from = ask.view === "month" && ask.day ? ask.day : (await plan({ view: "month" })).from;
    const day = picked(from, String(values["row"]), String(values["column"]));
    return day ? { open: `/planner/month/${day}` } : {};
  }
  return undefined;
};

const builtIn = (o: Openworks, shell: Shell, p: Place): Partial<Record<Destination, Screen>> => ({
  today: async (fill) => today((await o.data?.today?.()) ?? quiet, shell.org === null, fill),
  orders: async (fill) => orders((await o.data?.orders?.(p.picked)) ?? { orders: [], picked: null }, one(which, p.which, "open"), fill),
  approvals: async () => approvals((await o.data?.approvals?.()) ?? { waiting: [], decided: [] }, one(kinds, p.which, "all")),
  projects: projects(o.read?.projects),
  ...(o.report ? { reports: report(o.report) } : {}),
  crew: crew(o.read?.crew),
  planner: async (fill) => {
    const ask = rest(p);
    const plan = plans(o, p);
    return plan ? planner(ask, await plan(ask), fill) : { blocks: [] };
  },
});

export const openworks = (o: Openworks): Local => ({
  screen: async (path) => {
    const p = place(path);
    const shell = (await o.shell?.()) ?? { org: null, waiting: 0 };
    const page = await (o.screens?.[p.at] ?? builtIn(o, shell, p)[p.at] ?? blank)(filler(o.slots ?? {}), p.picked);
    return frame(p.at, shell, page);
  },
  act: async (a, path) => {
    const p = place(path);
    const plan = plans(o, p);
    const steered = plan ? await steer(plan, a, p) : undefined;
    if (steered) return steered;
    if (o.screens?.[p.at] || !own.includes(p.at)) return o.act?.(a, path) ?? {};
    if (a.action === "which") return { open: `${p.path}?which=${String([a.values?.["which"]].flat()[0])}` };
    if (a.action === "open-setup") return { open: "/setup" };
    return o.act?.(a, path) ?? {};
  },
});

const inline = { compact: "inline", wide: "inline" } as const;

const layout = (path: string): Layout => ({
  format: 1,
  root: { type: "nav", id: "root", place: inline, transition: "none", slots: { main: [{ type: "screen", id: "main", source: "openworks", path, place: inline, transition: "none" }] } },
});

export function mount(o: Mount): { close(): void } {
  const look = Object.assign(document.createElement("style"), { textContent: `${theme()}\nhtml{color:var(--fg)}.b-tabs{display:none}` });
  const page = draw({ root: o.root, layout: layout(place(location.hash).path), sources: { openworks: local(openworks(o)) } });
  document.head.append(look);
  const go = () => page.layout(layout(place(location.hash).path));
  addEventListener("hashchange", go);
  return {
    close() {
      removeEventListener("hashchange", go);
      page.close();
      look.remove();
    },
  };
}
