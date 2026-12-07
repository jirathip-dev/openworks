import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, theme, type Openworks, type Reads } from "../src/index.ts";
import type { Approvals } from "../src/screens/approvals.ts";
import type { Order } from "../src/screens/orders.ts";
import type { Today } from "../src/screens/today.ts";

const design = new URL("../../docs/design/default-screens/", import.meta.url);
const fixtures = readdirSync(new URL("screens/", design)).map((f) => ({ f, s: JSON.parse(readFileSync(new URL(`screens/${f}`, design), "utf8")) }));
const fixture = (name: string) => {
  const hit = fixtures.find((x) => x.f === name);
  if (!hit) throw new Error(`no fixture ${name}`);
  return hit.s;
};
type Link = { href: string; current?: boolean; badge?: { count: number } };
type Nav = { brand: { label: string }; groups: { links: Link[] }[]; footer: Link[] };
const facts = (nav: Nav) => ({
  org: nav.brand.label === "New organisation" ? null : nav.brand.label,
  waiting: nav.groups[0]?.links.find((l) => l.href === "#approvals")?.badge?.count ?? 0,
});
const current = (nav: Nav) => [...(nav.groups[0]?.links ?? []), ...nav.footer].find((l) => l.current)?.href.slice(1);
const drawn = async (path: string, o: Openworks) => {
  const b: Block = await openworks(o).screen(path);
  if (b.type !== "screen") throw new Error(`${path} drew a ${b.type}`);
  return { ...b, blocks: b.blocks ?? [] };
};
const filled = { org: "Northgate Works", waiting: 3 };

test("the theme wears the approved design's colours, type and layout", () => {
  const approved = readFileSync(new URL("openworks.css", design), "utf8");
  const looks = approved.slice(0, approved.indexOf("sans-serif}") + "sans-serif}".length);
  assert.ok(theme().startsWith(looks));
  assert.ok(theme().endsWith(readFileSync(new URL("layout.css", design), "utf8")));
  assert.match(theme(), /\{border-width:2px\}button::before,a\.btn::before\{content:none\}.*button\.primary,a\.btn\.primary\{background:var\(--l\);color:var\(--bg\)/);
});

test("every design screen's rail, brand and Approvals count come from the shell", async () => {
  assert.equal(fixtures.length, 22);
  for (const { f, s } of fixtures) {
    const got = await drawn(`/${current(s.blocks[0])}`, { shell: () => facts(s.blocks[0]) });
    assert.deepEqual(got.blocks[0], s.blocks[0], f);
    if (!f.startsWith("planner-")) assert.deepEqual([got.id, got.title], [s.id, s.title], f);
  }
});

test("a host's screen replaces a destination and keeps the rail", async () => {
  const today = fixture("today.filled.json");
  const got = await drawn("/today", { shell: () => filled, screens: { today: () => ({ actions: today.actions, blocks: today.blocks.slice(1) }) } });
  assert.deepEqual(got, today);
});

test("a pack fills its slot with its own section, and with no pack the slot is absent", async () => {
  const want = fixture("today.filled.json").blocks.find((b: Block) => b.id === "pack-today");
  const screens: Openworks["screens"] = { today: (fill) => ({ blocks: fill("pack-today") }) };
  const packed = await drawn("/today", { screens, slots: { "pack-today": [{ pack: "Example pack", blocks: want.blocks }] } });
  const { footer: _, ...section } = want;
  assert.deepEqual(packed.blocks.slice(1), [section]);
  assert.deepEqual((await drawn("/today", { screens })).blocks.slice(1), []);
});

test("an unknown path opens Today", async () => {
  assert.equal((await drawn("/nowhere", {})).id, "today");
});

const pack = (slot: string, design: string) => {
  const b = JSON.stringify(fixture(design)).match(new RegExp(`"id":"${slot}","header":"Example pack","blocks":(\\[.*?\\]),"footer"`));
  if (!b?.[1]) throw new Error(`no ${slot} in ${design}`);
  return { [slot]: [{ pack: "Example pack", blocks: JSON.parse(b[1]) }] };
};
const unfooted = (design: string) => JSON.parse(JSON.stringify(fixture(design)).replaceAll(/,"footer":"A pack slot: [^"]*"/g, ""));

const designToday: Today = {
  jobs: 6,
  crews: 4,
  mine: [
    { job: "1042", title: "Install, Bay 4", project: "Harbour depot refit", crew: "Crew A", at: "07:30", onSite: true },
    { job: "1047", title: "Site survey", project: "Elm Street housing", crew: "Crew B", at: "09:00", onSite: true },
    { job: "1051", title: "Inspection", project: "Civic library upgrade", crew: "Crew C", at: "13:00", onSite: false },
    { job: "1053", title: "Handover walk", project: "Riverside clinic", crew: "Crew D", at: "15:30", onSite: false },
  ],
  due: [
    { job: "1042", title: "Install, Bay 4", crew: "Crew A", by: "17:00", late: false },
    { job: "1046", title: "Strip-out, Block A", crew: "Crew B", by: "yesterday", late: true },
  ],
  waiting: [
    { id: "w1", title: "Daily report", about: "Install, Bay 4 · Ana Silva", age: "2h", open: "/approvals/r881" },
    { id: "w2", title: "Job order JO-214", about: "Make good, Level 2", age: "5h", open: "/approvals/o214" },
    { id: "w4", title: "Daily report", about: "Site survey · Tomás Reyes", age: "1d", open: "/approvals/r879" },
  ],
};

const accepted: Order = { no: "JO-211", job: "Install, Bay 4", site: "Bay 4", crew: "Crew A", due: "2026-12-04", status: "accepted" };
const designOrders: Order[] = [
  accepted,
  { no: "JO-212", job: "Strip-out, Block A", site: "Block A", crew: "Crew B", due: "2026-12-01", status: "accepted" },
  { no: "JO-214", job: "Make good, Level 2", site: "Main hall", crew: "Crew C", due: "2026-12-10", status: "to approve" },
  { no: "JO-215", job: "Install, Bay 6", site: "Bay 6", crew: "Crew A", due: "2026-12-10", status: "issued" },
  { no: "JO-216", job: "Gatehouse repair", site: "Gatehouse", crew: null, due: "2026-12-08", status: "draft" },
];
const jo211 = { scope: "Fix the frames along the north wall of Bay 4 and leave the bay clear for the next crew.", days: "30 Nov to 4 Dec", equipment: ["Lift L-2", "Van V-1"], issued: "27 Nov", acceptedBy: "Ana Silva" };
const ordersData: Reads["orders"] = ({ picked }) => ({ orders: designOrders, picked: picked === "JO-211" ? { ...accepted, ...jo211 } : null });

const designApprovals: Approvals = {
  waiting: [
    {
      id: "r881",
      kind: "report",
      title: "Daily report · Install, Bay 4",
      subtitle: "Ana Silva · Tue 1 Dec",
      people: 3,
      hours: 22.5,
      done: "Frames up on the north wall: 14 of 18 fixed at the base plate. Sheeting starts tomorrow.",
      issues: "Rain 10:00 to 11:30; work stopped and the frames were covered.",
      photos: [
        { id: "p1", name: "North wall, frames up", src: "/files/north-wall.jpg" },
        { id: "p2", name: "Frames fixed at the base plate", src: "/files/frames-detail.jpg" },
        { id: "p3", name: "Rain over the bay at 10:00", src: "/files/rain.jpg" },
      ],
    },
    { id: "o214", kind: "order", title: "Job order JO-214 · Make good, Level 2", subtitle: "Priya Nair · for Crew C", facts: [["Days", "Thu 10 Dec"], ["Site", "Main hall"]] },
  ],
  decided: [
    { id: "x1", title: "Daily report · Survey", note: "approved by you", when: "Mon", approved: true },
    { id: "x2", title: "Daily report · Install, Bay 4", note: "returned: no photos", when: "Fri", approved: false },
  ],
};

test("Today, Job orders and Approvals draw the design's empty screens with no data", async () => {
  for (const [path, design] of [["/today", "today.empty.json"], ["/orders", "orders.empty.json"], ["/approvals", "approvals.empty.json"]] as const) {
    assert.deepEqual(await drawn(path, {}), fixture(design), design);
  }
});

test("Today draws the design's filled screen from its data and the pack's slot", async () => {
  const got = await drawn("/today", { shell: () => filled, read: { today: () => designToday }, slots: pack("pack-today", "today.filled.json") });
  assert.deepEqual(got, unfooted("today.filled.json"));
});

test("Job orders draw the design's filled screen with the picked order from the path", async () => {
  const got = await drawn("/orders/JO-211", { shell: () => filled, read: { orders: ordersData }, slots: pack("pack-order", "orders.filled.json") });
  assert.deepEqual(got, unfooted("orders.filled.json"));
});

test("Approvals draw the design's filled screen from what waits and what was decided", async () => {
  assert.deepEqual(await drawn("/approvals", { shell: () => filled, read: { approvals: () => designApprovals } }), fixture("approvals.filled.json"));
});

test("a daily report with no issues and no photos shows only its stat and work done", async () => {
  const quiet: Approvals = {
    waiting: [{ id: "r879", kind: "report", title: "Daily report · Site survey", subtitle: "Tomás Reyes · Mon 30 Nov", people: 2, hours: 15, done: "Levels taken across Bay 6 and the access road; the set-out pegs are in.", issues: "", photos: [] }],
    decided: [],
  };
  const card = (await drawn("/approvals", { read: { approvals: () => quiet } })).blocks.find((b) => b.id === "r879");
  assert.deepEqual(card?.type === "card" && card.blocks, [
    { type: "stat", id: "r879-crew", items: [{ label: "people", value: 2 }, { label: "hours", value: 15 }] },
    { type: "text", id: "r879-done", markdown: "**Work done**\nLevels taken across Bay 6 and the access road; the set-out pegs are in." },
  ]);
});

test("the chips filter orders by status and approvals by kind", async () => {
  const o: Openworks = { read: { orders: ordersData, approvals: () => designApprovals } };
  const answer = await openworks(o).act({ action: "which", screen: "orders", values: { which: ["draft"] } }, "/orders");
  assert.deepEqual(answer, { open: "/orders?which=draft" });
  const table = (await drawn(String(answer.open), o)).blocks.find((b) => b.id === "orders");
  assert.deepEqual(table?.type === "table" && table.rows.map((r) => r.id), ["JO-216"]);
  const open = (await drawn("/orders", o)).blocks.find((b) => b.id === "orders");
  assert.deepEqual(open?.type === "table" && open.rows.map((r) => r.id), ["JO-211", "JO-212", "JO-214", "JO-215", "JO-216"]);
  const done = (await drawn("/orders?which=done", o)).blocks.find((b) => b.id === "orders");
  assert.deepEqual(done?.type === "table" && done.rows, []);
  const cards = (await drawn("/approvals?which=orders", o)).blocks.filter((b) => b.type === "card").map((b) => b.id);
  assert.deepEqual(cards, ["o214"]);
});

test("Open setup goes to Setup and every other action reaches the host", async () => {
  const seen: string[] = [];
  const o: Openworks = { act: (a, path) => (seen.push(`${a.action} ${path}`), { toast: { title: "sent" } }) };
  assert.deepEqual(await openworks(o).act({ action: "open-setup", screen: "today" }, "/today"), { open: "/setup" });
  assert.deepEqual(await openworks(o).act({ action: "approve", screen: "approvals", block: "r881-ok" }, "/approvals"), { toast: { title: "sent" } });
  assert.deepEqual(seen, ["approve /approvals"]);
});
