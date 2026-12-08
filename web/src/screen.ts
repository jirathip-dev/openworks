import type { Action, Answer } from "@jirathip-dev/blocks";
import type { Destination, Fill, Page, Shell } from "./shell.ts";

/// Where a path points: its destination, the parts after it, the first of them, and the `which` filter.
export type At = { at: Destination; path: string; rest: string[]; picked: string | null; which: string | null };

/// What a page is drawn with: the place, the shell and the slots' filler.
export type Drawn = At & { shell: Shell; fill: Fill };

/// One default screen: its data with no reader, its page from that data, and the actions it answers itself, `host` passing one (or another in its place) on.
export type Entry<Data> = {
  none: Data;
  page: (data: Data, at: Drawn) => Page;
  act?: (a: Action, at: At, read: (() => Promise<Data>) | undefined, host: (a?: Action) => Promise<Answer>) => Answer | undefined | Promise<Answer | undefined>;
};

export const one = <T extends string>(options: readonly T[], value: string | null, or: T): T => options.find((o) => o === value) ?? or;

export const filtered = (a: Action, at: At): Answer | undefined => (a.action === "which" ? { open: `${at.path}?which=${String([a.values?.["which"]].flat()[0])}` } : undefined);
