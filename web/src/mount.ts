import type { Action, Answer } from "@jirathip-dev/blocks";
import { local, mount as draw, type Layout, type Local } from "@jirathip-dev/blocks/shell";
import { asked, picked, planner, type Planning } from "./planner.ts";
import { projects, type Projects } from "./projects.ts";
import { destinations, filler, frame, type Destination, type Page, type Screen, type Shell, type Slots } from "./shell.ts";
import { theme } from "./theme.ts";
import { crew, type Crews } from "./crew.ts";

export type Openworks = {
  shell?: () => Shell | Promise<Shell>;
  screens?: Partial<Record<Destination, Screen>>;
  slots?: Slots;
  act?: (a: Action, path: string) => Answer | Promise<Answer>;
  read?: { projects?: (picked: string | null) => Projects | Promise<Projects>; crew?: () => Crews | Promise<Crews>; planner?: Planning };
};

export type Mount = Openworks & { root: HTMLElement };

const parts = (path: string) => path.replace(/^[#/]+/, "").split("/");

const destination = (path: string): Destination => destinations.find((d) => d.id === parts(path)[0])?.id ?? "today";

const blank: Screen = () => ({ blocks: [] });

const plans = (o: Openworks, path: string): Planning | undefined => (destination(path) === "planner" && !o.screens?.planner ? o.read?.planner : undefined);

const page = async (o: Openworks, path: string): Promise<Page> => {
  const fill = filler(o.slots ?? {});
  const plan = plans(o, path);
  if (!plan) return (o.screens?.[destination(path)] ?? defaults(o)[destination(path)] ?? blank)(fill, parts(path)[1] || null);
  const ask = asked(parts(path).slice(1));
  return planner(ask, await plan(ask), fill);
};

const steer = async (o: Openworks, a: Action, path: string): Promise<Answer | undefined> => {
  const plan = plans(o, path);
  const values = a.values ?? {};
  if (!plan) return undefined;
  if (a.action === "new-job") return { open: "/planner/new" };
  if (a.action === "view") {
    const view = [values.view].flat()[0];
    if (view === "timeline") return { open: "/planner" };
    if (view === "month" || view === "table") return { open: `/planner/${view}` };
    return {};
  }
  if (a.action === "pick-day") {
    const ask = asked(parts(path).slice(1));
    const from = ask.view === "month" && ask.day ? ask.day : (await plan({ view: "month" })).from;
    const day = picked(from, String(values.row), String(values.column));
    return day ? { open: `/planner/month/${day}` } : {};
  }
  return undefined;
};

const defaults = (o: Openworks): Partial<Record<Destination, Screen>> => ({ projects: projects(o.read?.projects), crew: crew(o.read?.crew) });

export const openworks = (o: Openworks): Local => ({
  screen: async (path) => frame(destination(path), (await o.shell?.()) ?? { org: null, waiting: 0 }, await page(o, path)),
  act: async (a, path) => (await steer(o, a, path)) ?? (await o.act?.(a, path)) ?? {},
});

const inline = { compact: "inline", wide: "inline" } as const;

const layout = (path: string): Layout => ({
  format: 1,
  root: { type: "nav", id: "root", place: inline, transition: "none", slots: { main: [{ type: "screen", id: "main", source: "openworks", path, place: inline, transition: "none" }] } },
});

export function mount(o: Mount): { close(): void } {
  const look = Object.assign(document.createElement("style"), { textContent: `${theme()}\nhtml{color:var(--fg)}.b-tabs{display:none}` });
  const here = () => layout(`/${parts(location.hash).join("/")}`);
  const shown = draw({ root: o.root, layout: here(), sources: { openworks: local(openworks(o)) } });
  document.head.append(look);
  const go = () => shown.layout(here());
  addEventListener("hashchange", go);
  return {
    close() {
      removeEventListener("hashchange", go);
      shown.close();
      look.remove();
    },
  };
}
