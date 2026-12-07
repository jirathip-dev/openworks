import type { Block } from "@jirathip-dev/blocks";
import { filtered, one, type Entry } from "../screen.ts";
import { chips, listed, type Page } from "../shell.ts";

export type Waiting = { id: string; kind: "report" | "order"; title: string; subtitle: string; facts: [string, string][] };

export type Decided = { id: string; title: string; note: string; when: string; approved: boolean };

export type Approvals = { waiting: Waiting[]; decided: Decided[] };

export const kinds = ["all", "reports", "orders"] as const;

export type Kinds = (typeof kinds)[number];

const card = (w: Waiting): Block => ({
  type: "card",
  id: w.id,
  kind: "ask",
  title: w.title,
  subtitle: w.subtitle,
  blocks: [{ type: "list", id: `${w.id}-facts`, rows: w.facts.map(([title, value], i) => ({ type: "row", id: `${w.id}-f${i}`, title, value })) }],
  buttons: [
    { type: "button", id: `${w.id}-ok`, label: "Approve", action: "approve", style: "primary" },
    { type: "button", id: `${w.id}-back`, label: "Return", action: "return" },
  ],
});

const decided = (d: Decided): Block => ({
  type: "row",
  id: d.id,
  title: d.title,
  subtitle: d.note,
  value: d.when,
  badge: d.approved ? { text: "approved", tone: "ok" } : { text: "returned", tone: "warn" },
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
