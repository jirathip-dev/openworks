import type { Action, Answer } from "@jirathip-dev/blocks";
import { local, mount as draw, type Layout, type Local } from "@jirathip-dev/blocks/shell";
import { report, type DailyReport } from "./report.ts";
import { destinations, filler, frame, type Destination, type Screen, type Shell, type Slots } from "./shell.ts";
import { projects, type Projects } from "./projects.ts";
import { theme } from "./theme.ts";

export type Openworks = {
  shell?: () => Shell | Promise<Shell>;
  screens?: Partial<Record<Destination, Screen>>;
  slots?: Slots;
  report?: () => DailyReport | Promise<DailyReport>;
  act?: (a: Action, path: string) => Answer | Promise<Answer>;
  read?: { projects?: (picked: string | null) => Projects | Promise<Projects> };
};

export type Mount = Openworks & { root: HTMLElement };

const parts = (path: string) => path.replace(/^[#/]/, "").split("/");

const destination = (path: string): Destination => destinations.find((d) => d.id === parts(path)[0])?.id ?? "today";

const blank: Screen = () => ({ blocks: [] });

const defaults = (o: Openworks): Partial<Record<Destination, Screen>> => ({
  projects: projects(o.read?.projects),
  ...(o.report ? { reports: report(o.report) } : {}),
});

export const openworks = (o: Openworks): Local => ({
  screen: async (path) => {
    const at = destination(path);
    const page = await (o.screens?.[at] ?? defaults(o)[at] ?? blank)(filler(o.slots ?? {}), parts(path)[1] || null);
    return frame(at, (await o.shell?.()) ?? { org: null, waiting: 0 }, page);
  },
  act: (a, path) => o.act?.(a, path) ?? {},
});

const inline = { compact: "inline", wide: "inline" } as const;

const layout = (at: Destination): Layout => ({
  format: 1,
  root: { type: "nav", id: "root", place: inline, transition: "none", slots: { main: [{ type: "screen", id: "main", source: "openworks", path: `/${at}`, place: inline, transition: "none" }] } },
});

export function mount(o: Mount): { close(): void } {
  const look = Object.assign(document.createElement("style"), { textContent: `${theme()}\nhtml{color:var(--fg)}.b-tabs{display:none}` });
  const page = draw({ root: o.root, layout: layout(destination(location.hash)), sources: { openworks: local(openworks(o)) } });
  document.head.append(look);
  const go = () => page.layout(layout(destination(location.hash)));
  addEventListener("hashchange", go);
  return {
    close() {
      removeEventListener("hashchange", go);
      page.close();
      look.remove();
    },
  };
}
