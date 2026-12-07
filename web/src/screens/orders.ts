import type { Block, Column, Label, TableRow } from "@jirathip-dev/blocks";
import { filtered, one, type Entry } from "../screen.ts";
import { chips, type Fill, type Page } from "../shell.ts";

export type OrderStatus = "draft" | "issued" | "to approve" | "accepted" | "done";

export type Order = { no: string; job: string; site: string; crew: string | null; due: string; status: OrderStatus };

export type Picked = Order & { scope: string; days: string; equipment: string[]; issued?: string; acceptedBy?: string };

export type Orders = { orders: Order[]; picked: Picked | null };

export const which = ["open", "draft", "done", "all"] as const;

export type Which = (typeof which)[number];

const tones: Record<OrderStatus, Label["tone"]> = { draft: "mute", issued: "info", "to approve": "needs", accepted: "working", done: "ok" };

const shown: Record<Which, (s: OrderStatus) => boolean> = {
  open: (s) => s !== "done",
  draft: (s) => s === "draft",
  done: (s) => s === "done",
  all: () => true,
};

const columns: Column[] = [
  { id: "no", label: "Order", kind: "text", phone: "meta" },
  { id: "job", label: "Job", kind: "text", phone: "title", width: 20 },
  { id: "site", label: "Site", kind: "text", phone: "hide" },
  { id: "to", label: "Issued to", kind: "text", phone: "value" },
  { id: "due", label: "Due", kind: "date", phone: "hide" },
  { id: "status", label: "Status", kind: "tone", phone: "tag" },
];

const row = (o: Order): TableRow => ({
  id: o.no,
  cells: { no: o.no, job: o.job, site: o.site, to: o.crew ?? "no crew", due: o.due, status: { text: o.status, tone: tones[o.status] } },
  tap: { open: `/orders/${o.no}` },
});

const step = (status: OrderStatus): string => (status === "to approve" ? "issued" : status);

const order = (p: Picked, fill: Fill): Block[] => [
  {
    type: "steps",
    id: "order-steps",
    current: step(p.status),
    steps: [
      { id: "draft", label: "Draft" },
      { id: "issued", label: "Issued", ...(p.issued ? { sub: p.issued } : {}) },
      { id: "accepted", label: "Accepted", ...(p.acceptedBy ? { sub: p.acceptedBy } : {}) },
      { id: "done", label: "Done" },
    ],
  },
  { type: "text", id: "scope", markdown: `**Scope.** ${p.scope}` },
  {
    type: "list",
    id: "order-facts",
    rows: [
      ["Crew", p.crew ?? "no crew"],
      ["Days", p.days],
      ["Equipment", p.equipment.join(", ") || "none"],
    ].map(([title, value], i) => ({ type: "row", id: `o${i + 1}`, title, value })),
  },
  ...fill("pack-order"),
  { type: "button", id: "print", label: "Print", action: "print" },
  ...(p.status === "accepted" ? [{ type: "button", id: "done", label: "Mark done", action: "mark-done", style: "primary" } as const] : []),
];

export const orders = (o: Orders, at: Which, fill: Fill): Page => {
  const rows = o.orders.filter((x) => shown[at](x.status)).map(row);
  return {
    actions: [{ action: "new-order", label: "New order" }],
    blocks: [
      chips(which, at),
      {
        type: "table",
        id: "orders",
        title: "Job orders",
        columns,
        rows,
        ...(rows.length ? { sort: { by: "due", dir: "asc" }, filter: true } : { empty: "No job orders yet. An order tells a crew what to do on a job, and prints for the site." }),
      },
      {
        type: "section",
        id: "order",
        header: o.picked ? `${o.picked.no} · ${o.picked.job}` : "Order",
        blocks: o.picked ? order(o.picked, fill) : [{ type: "text", id: "order-none", markdown: "Pick an order to see it." }],
        side: true,
      },
    ],
  };
};

export const screen: Entry<Orders> = {
  none: { orders: [], picked: null },
  page: (o, at) => orders(o, one(which, at.which, "open"), at.fill),
  act: filtered,
};
