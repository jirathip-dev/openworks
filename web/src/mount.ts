import type { Action, Answer } from "@jirathip-dev/blocks";
import { local, mount as draw, type Layout, type Local, type OnFile } from "@jirathip-dev/blocks/shell";
import { address, boxed } from "./box.ts";
import { camera } from "./camera.ts";
import { photoAnswer, photoPage, type Photographed } from "./photo.ts";
import type { At, Drawn, Entry } from "./screen.ts";
import * as screens from "./screens.ts";
import { destinations, filler, frame, type Destination, type Page, type Screen, type Shell, type Slots } from "./shell.ts";
import { theme } from "./theme.ts";
import { entry, first } from "./entry.ts";

type Screens = typeof screens;

type DataOf<K extends keyof Screens> = Screens[K]["screen"] extends Entry<infer Data> ? Data : never;

export type Reads = { [K in keyof Screens]?: (at: At) => DataOf<K> | Promise<DataOf<K>> };

export type Openworks = {
  shell?: () => Shell | Promise<Shell>;
  screens?: Partial<Record<Destination, Screen>>;
  slots?: Slots;
  read?: Reads;
  act?: (a: Action, path: string) => Answer | Promise<Answer>;
  photo?: Photographed;
  file?: OnFile;
};

export type Mount = Openworks & { root: HTMLElement };

type Named = keyof Screens extends Destination ? true : never;

const named: Named = true;

const entries: { [K in keyof Screens]: { screen: Entry<DataOf<K>> } } = screens;

const built = (at: Destination): at is keyof Screens => named && Object.hasOwn(entries, at);

const place = (path: string): At => {
  const url = address(path);
  const [head, ...rest] = url.pathname.split("/").filter(Boolean);
  const at = destinations.find((d) => d.id === head)?.id ?? "today";
  return { at, path: url.pathname, rest, picked: rest[0] ?? null, which: url.searchParams.get("which") };
};

const reader = <K extends keyof Screens>(o: Openworks, k: K, at: At): (() => Promise<DataOf<K>>) | undefined => {
  const read = o.read?.[k];
  return read && (async () => read(at));
};

const paged = async <K extends keyof Screens>(o: Openworks, k: K, at: Drawn): Promise<Page> => {
  const { screen } = entries[k];
  return screen.page((await reader(o, k, at)?.()) ?? screen.none, at);
};

const page = async (o: Openworks, at: Drawn): Promise<Page> => (built(at.at) ? paged(o, at.at, at) : { blocks: [] });

const answer = <K extends keyof Screens>(o: Openworks, k: K, a: Action, at: At, host: (a?: Action) => Promise<Answer>) => entries[k].screen.act?.(a, at, reader(o, k, at), host);

export const openworks = (o: Openworks): Local => ({
  screen: async (path) => {
    const at = place(path);
    const shell = (await o.shell?.()) ?? { org: null, waiting: 0 };
    const fill = filler(o.slots ?? {});
    const [photo, own] = [await photoPage(o.photo, at), o.screens?.[at.at]];
    const drawn = photo ?? (own ? await own(fill, at.picked) : await page(o, { ...at, shell, fill }));
    return boxed(frame(at.at, shell, drawn), path);
  },
  act: async (a, path) => {
    const at = place(path);
    const host = async (b: Action = a) => (await o.act?.(b, path)) ?? {};
    const photo = await photoAnswer(o.photo, a, at);
    const mine = photo === null && !o.screens?.[at.at] && built(at.at) ? await answer(o, at.at, a, at, host) : photo;
    return mine ?? (await host());
  },
});

const inline = { compact: "inline", wide: "inline" } as const;

const layout = (path: string): Layout => ({
  format: 1,
  root: { type: "nav", id: "root", place: inline, transition: "none", slots: { main: [{ type: "screen", id: "main", source: "openworks", path, place: inline, transition: "none" }] } },
});

export function mount(o: Mount): { close(): void } {
  const look = Object.assign(document.createElement("style"), { textContent: `${theme()}\nhtml{color:var(--fg)}.b-tabs{display:none}` });
  const page = draw({ root: o.root, layout: layout(place(first(location.hash, entry())).path), sources: { openworks: local(openworks(o)) }, blocks: { camera }, ...(o.file ? { file: o.file } : {}) });
  document.head.append(look);
  const go = () => page.layout(layout(place(first(location.hash, entry())).path));
  addEventListener("hashchange", go);
  return {
    close() {
      removeEventListener("hashchange", go);
      page.close();
      look.remove();
    },
  };
}
