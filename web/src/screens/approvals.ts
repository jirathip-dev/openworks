import type { Block } from "@jirathip-dev/blocks";
import { filtered, one, type Entry } from "../screen.ts";
import { chips, listed, type Page } from "../shell.ts";
import type { Photo } from "./reports.ts";
import { becomes, lineTable, quote, type Line, type Mark } from "./requests.ts";

type Asked = { id: string; title: string; subtitle: string };

export type Waiting =
  | (Asked & { kind: "report"; people: number; hours: number; done: string; issues: string; photos: Photo[] })
  | (Asked & { kind: "order"; facts: [string, string][] })
  | (Asked & { kind: "request"; lines: Line[]; days: number; by: string; note: string; mark?: Mark; refused?: string });

export type Decided = { id: string; title: string; note: string; when: string; approved: boolean; kind?: "request" };

export type Approvals = { waiting: Waiting[]; decided: Decided[] };

export const kinds = ["all", "reports", "orders", "requests"] as const;

export type Kinds = (typeof kinds)[number];

const report = (r: Extract<Waiting, { kind: "report" }>): Block[] => [
  { type: "stat", id: `${r.id}-crew`, items: [{ label: "people", value: r.people }, { label: "hours", value: r.hours }] },
  { type: "text", id: `${r.id}-done`, markdown: `**Work done**\n${r.done}` },
  ...(r.issues ? [{ type: "text", id: `${r.id}-issues`, tone: "warn", markdown: `**Issues**\n${r.issues}` } as const] : []),
  ...(r.photos.length ? [{ type: "images", id: `${r.id}-photos`, size: "small", items: r.photos.map((p) => ({ src: p.src, alt: p.name })) } as const] : []),
];

const request = (r: Extract<Waiting, { kind: "request" }>): Block[] => [
  lineTable(`${r.id}-lines`, r.lines, r.mark),
  ...becomes(`${r.id}-becomes`, r.lines, r.days),
  ...(r.note ? [quote(`${r.id}-note`, r.by, r.note)] : []),
  ...(r.refused ? [{ type: "text", id: `${r.id}-refused`, tone: "bad", markdown: `**Not approved, nothing changed.** ${r.refused}` } as const] : []),
];

const blocks = (w: Waiting): Block[] => {
  switch (w.kind) {
    case "report":
      return report(w);
    case "request":
      return request(w);
    default:
      return [{ type: "list", id: `${w.id}-facts`, rows: w.facts.map(([title, value], i) => ({ type: "row", id: `${w.id}-f${i}`, title, value })) }];
  }
};

const card = (w: Waiting): Block => ({
  type: "card",
  id: w.id,
  kind: "ask",
  title: w.title,
  subtitle: w.subtitle,
  blocks: blocks(w),
  buttons: [
    { type: "button", id: `${w.id}-ok`, label: "Approve", action: "approve", style: "primary" },
    w.kind === "request" ? { type: "button", id: `${w.id}-back`, label: "Decline", action: "decline" } : { type: "button", id: `${w.id}-back`, label: "Return", action: "return" },
  ],
});

const decided = (d: Decided): Block => ({
  type: "row",
  id: d.id,
  title: d.title,
  subtitle: d.note,
  value: d.when,
  badge: d.approved ? { text: "approved", tone: "ok" } : { text: d.kind === "request" ? "declined" : "returned", tone: "warn" },
});

export const approvals = (a: Approvals, at: Kinds): Page => {
  const cards = a.waiting.filter((w) => at === "all" || `${w.kind}s` === at).map(card);
  return {
    blocks: [
      chips(kinds, at),
      ...(cards.length ? cards : [{ type: "text", id: "none", markdown: "Nothing waits for your approval. Daily reports and job orders sent to you appear here." } as const]),
      listed("decided", "Decided", a.decided.map(decided), "Nothing decided yet.", true),
    ],
  };
};

export const screen: Entry<Approvals> = {
  none: { waiting: [], decided: [] },
  page: (a, at) => approvals(a, one(kinds, at.which, "all")),
  act: filtered,
};
