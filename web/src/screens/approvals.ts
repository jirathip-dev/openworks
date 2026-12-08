import type { Block } from "@jirathip-dev/blocks";
import { filtered, one, type Entry } from "../screen.ts";
import { chips, listed, type Page } from "../shell.ts";
import { actualCells, actualColumns, type CrewRow, type Photo } from "./reports.ts";
import { crewTable, grouped, issueBadge, openIssues, type Issue, type Line } from "./requests.ts";

type Asked = { id: string; title: string; subtitle: string };

export type Waiting =
  | (Asked & { kind: "report"; rows: CrewRow[]; done: string; issues: Issue[]; photos: Photo[] })
  | (Asked & { kind: "order"; facts: [string, string][] })
  | (Asked & { kind: "request"; lines: Line[]; issues: Issue[]; refused?: string });

export type Decided = { id: string; title: string; note: string; when: string; approved: boolean; kind?: "request" };

export type Notice = { id: string; title: string; what: string; when: string; warn?: boolean };

export type Approvals = { waiting: Waiting[]; decided: Decided[]; notices?: Notice[] };

export const kinds = ["all", "reports", "orders", "requests"] as const;

export type Kinds = (typeof kinds)[number];

const line = (id: string, label: string, value: string): Block => ({ type: "text", id, markdown: `**${label}** · ${value}` });

const report = (r: Extract<Waiting, { kind: "report" }>): Block[] => [
  crewTable(r.id, r.rows, "position", actualCells, actualColumns, false, `${r.id}-crew`),
  ...openIssues(r.id, r.issues),
  ...(r.done ? [line(`${r.id}-done`, "Work done", r.done)] : []),
  ...(r.photos.length ? [line(`${r.id}-photos`, "Photos", String(r.photos.length))] : []),
];

const summary = (prefix: string, lines: Line[]): Block => ({
  type: "table",
  id: `${prefix}-crew`,
  filter: false,
  columns: [
    { id: "position", label: "Position", kind: "text", sort: false, phone: "title" },
    { id: "count", label: "Count", kind: "number", total: "sum", sort: false, phone: "value" },
    { id: "hours", label: "Hours a day", kind: "number", total: "sum", sort: false, phone: "meta" },
    { id: "named", label: "Named", kind: "text", sort: false, phone: "meta" },
  ],
  rows: grouped(lines, "position").map(([p, ls]) => ({
    id: `${prefix}-${p.toLowerCase().replace(/\s+/g, "-")}`,
    cells: {
      position: p,
      count: ls.reduce((n, l) => n + l.heads, 0),
      hours: ls.reduce((n, l) => n + l.heads * l.hours, 0),
      named: ls.flatMap((l) => (l.worker ? [l.worker] : [])).join(", ") || "–",
    },
  })),
});

const request = (r: Extract<Waiting, { kind: "request" }>): Block[] => [
  summary(r.id, r.lines),
  ...openIssues(r.id, r.issues),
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
  ...(w.kind === "order" ? {} : issueBadge(w.issues)),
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

const notice = (n: Notice): Block => ({
  type: "row",
  id: n.id,
  title: n.title,
  subtitle: n.warn ? { text: n.what, tone: "warn" } : n.what,
  value: n.when,
  badge: { text: "you can decide it", tone: "info" },
  accessory: "chevron",
});

export const approvals = (a: Approvals, at: Kinds): Page => {
  const cards = a.waiting.filter((w) => at === "all" || `${w.kind}s` === at).map(card);
  return {
    blocks: [
      chips(kinds, at),
      ...(cards.length ? cards : [{ type: "text", id: "none", markdown: "Nothing waits for your approval. Daily reports and job orders sent to you appear here." } as const]),
      ...(a.notices?.length ? [listed("notices", "Notifications", a.notices.map(notice), "", true)] : []),
      listed("decided", "Decided", a.decided.map(decided), "Nothing decided yet.", true),
    ],
  };
};

export const screen: Entry<Approvals> = {
  none: { waiting: [], decided: [] },
  page: (a, at) => approvals(a, one(kinds, at.which, "all")),
  act: filtered,
};
