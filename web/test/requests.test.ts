import assert from "node:assert/strict";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, type Openworks } from "../src/index.ts";
import type { Approvals } from "../src/screens/approvals.ts";
import type { Line, Request } from "../src/screens/requests.ts";

const lines: Line[] = [
  { id: "l1", position: "Helper", heads: 3, hours: 8, worker: null, marked: true },
  { id: "l2", position: "Lead hand", heads: 1, hours: 8, worker: "Ben Okafor", marked: true },
  { id: "l3", position: "Driver", heads: 1, hours: 4, worker: null, marked: false },
];
const mark = { column: "Ticket", toggle: "Ticket needed · Example pack" };
const draft: Request = {
  id: "q41",
  jobs: ["Install, Bay 4", "Strip-out, Block A"],
  job: "Install, Bay 4",
  run: ["2026-12-14", "2026-12-15", "2026-12-16", "2026-12-17"],
  days: ["2026-12-14", "2026-12-15", "2026-12-17"],
  note: "North side first. Gate opens 07:00.",
  status: "draft",
  by: "Ana Silva",
  lines,
  positions: ["Helper", "Lead hand", "Driver"],
  people: ["Ana Silva", "Ben Okafor"],
  mark,
  mine: [{ id: "q41", job: "Install, Bay 4", when: "Mon 14 to Thu 17 Dec", people: 5, status: "draft" }],
};

const at = (x: unknown, ...path: (string | number)[]): unknown => path.reduce<unknown>((v, k) => (v !== null && typeof v === "object" ? Reflect.get(v, k) : undefined), x);
const list = (x: unknown): unknown[] => (Array.isArray(x) ? x : []);
const all = (b: unknown): unknown[] => {
  if (!b || typeof b !== "object") return [];
  const own = "type" in b && "id" in b ? [b] : [];
  return [...own, ...Object.values(b).flatMap((v) => (Array.isArray(v) ? v.flatMap(all) : all(v)))];
};
const find = (b: unknown, id: string): unknown => all(b).find((x) => at(x, "id") === id);
const pick = (x: unknown, ...keys: string[]) => list(x).map((v) => (keys.length === 1 ? at(v, keys[0] ?? "") : keys.map((k) => at(v, k))));
const drawn = async (o: Openworks, path: string): Promise<Block> => openworks(o).screen(path);
const asked = (r: Request, path = "/requests/q41", more: Openworks = {}) => drawn({ read: { requests: () => r }, ...more }, path);
const buttons = (b: unknown) => all(b).filter((x) => at(x, "type") === "button").map((x) => at(x, "label"));

test("a draft request draws its days, its lines as one table with the pack's mark, and what it becomes", async () => {
  const b = await asked(draft);
  assert.deepEqual(at(b, "actions"), [{ action: "save", label: "Save draft" }]);
  assert.equal(at(b, "title"), "Manpower request");
  const rail = list(at(find(b, "nav"), "groups", 0, "links")).find((l) => at(l, "href") === "#requests");
  assert.deepEqual([at(rail, "label"), at(rail, "current")], ["Manpower requests", true]);
  assert.deepEqual(at(find(b, "days"), "selected"), draft.days);
  assert.deepEqual(
    pick(at(find(b, "line-table"), "rows"), "cells"),
    [
      { position: "Helper", heads: 3, hours: 8, who: "anyone", mark: { text: "ticket", tone: "info" } },
      { position: "Lead hand", heads: 1, hours: 8, who: "Ben Okafor", mark: { text: "ticket", tone: "info" } },
      { position: "Driver", heads: 1, hours: 4, who: "anyone" },
    ],
  );
  assert.deepEqual(at(find(b, "becomes-stat"), "items"), [
    { label: "seats", value: 5 },
    { label: "days", value: 3 },
    { label: "h", value: 108 },
  ]);
  assert.deepEqual(buttons(b), ["Add a line", "Send for approval", "Discard draft"]);
});

test("tapping a line opens it in place with its fields, the pack's toggle among them", async () => {
  const o: Openworks = { read: { requests: () => draft } };
  const tap = at(find(await drawn(o, "/requests/q41"), "line-table"), "rows", 0, "tap");
  assert.deepEqual(tap, { action: "line", values: { line: "l1" } });
  const answer = await openworks(o).act({ screen: "request", action: "line", values: { line: "l1" } }, "/requests/q41");
  assert.deepEqual(answer, { open: "/requests/q41?which=l1" });
  const b = await drawn(o, answer.open ?? "");
  assert.deepEqual(
    pick(at(find(b, "l1-form"), "fields"), "name", "value"),
    [
      ["position", "Helper"],
      ["heads", "3"],
      ["hours", "8"],
      ["worker", "Anyone"],
      ["mark", true],
    ],
  );
  assert.deepEqual(pick(at(find(b, "line-table"), "rows"), "id"), ["l2", "l3"]);
});

test("a sent request can be changed and sent again or withdrawn, never discarded", async () => {
  const b = await asked({ ...draft, status: "submitted", sent: "Priya Nair, Mon 7 Dec 09:12" });
  assert.equal(at(b, "actions"), undefined);
  assert.match(String(at(find(b, "state"), "markdown")), /Changing it sends it again/);
  assert.deepEqual(buttons(b), ["Add a line", "Save and send again", "Withdraw"]);
  assert.equal(at(find(b, "withdraw"), "confirm", "ok"), "Withdraw");
});

test("a declined request quotes the approver and is sent again, with no withdraw", async () => {
  const b = await asked({ ...draft, status: "declined", decided: { by: "Priya Nair", when: "Tue 8 Dec", note: "Only two helpers free that week." } });
  assert.deepEqual(at(find(b, "decline-note"), "parts"), [
    { part: "quote", spans: [{ text: "Only two helpers free that week." }] },
    { part: "para", spans: [{ text: "Priya Nair, Tue 8 Dec", italic: true }] },
  ]);
  assert.deepEqual(buttons(b), ["Add a line", "Send again"]);
});

test("an approved request is read only and says what each line became", async () => {
  const b = await asked({ ...draft, status: "approved", decided: { by: "Priya Nair", when: "Tue 8 Dec", note: "" } });
  assert.equal(all(b).filter((x) => at(x, "type") === "form" || at(x, "type") === "chips").length, 0);
  assert.match(String(at(find(b, "state"), "markdown")), /5 seats are on the plan for Install, Bay 4 on Mon 14, Tue 15 and Thu 17 Dec/);
  assert.deepEqual(
    list(at(find(b, "asked-table"), "rows")).map((r) => at(r, "cells", "became")),
    ["3 open seats", "1 seat, filled", "1 open seat"],
  );
  assert.deepEqual(buttons(b), ["New request for this job"]);
});

test("with no pack the lines have no mark column, and a pack's blocks fill its request slot", async () => {
  const bare = await asked({ ...draft, mark: undefined }, "/requests/q41?which=l1");
  assert.deepEqual(pick(at(find(bare, "line-table"), "columns"), "id"), ["position", "heads", "hours", "who"]);
  assert.equal(list(at(find(bare, "l1-form"), "fields")).length, 4);
  assert.equal(find(bare, "pack-request"), undefined);
  const slotted = await asked(draft, "/requests/q41", { slots: { "pack-request": [{ pack: "Example pack", blocks: [{ type: "text", id: "x", markdown: "x" }] }] } });
  assert.equal(at(find(slotted, "pack-request"), "header"), "Example pack");
});

const waiting: Approvals = {
  waiting: [
    { kind: "request", id: "a2", title: "Manpower request · Install, Bay 4", subtitle: "Ana Silva · Mon 14, Tue 15, Thu 17 Dec", lines, days: 3, by: "Ana Silva", note: "North side first.", mark },
    { kind: "order", id: "o214", title: "Job order JO-214", subtitle: "Priya Nair", facts: [["Days", "Thu 10 Dec"]] },
  ],
  decided: [{ id: "x4", title: "Manpower request · Library", note: "declined: job moved", when: "Fri", approved: false, kind: "request" }],
};

test("a request waits in approvals as one card to approve or decline, and the requests chip shows only requests", async () => {
  const b = await drawn({ read: { approvals: () => waiting } }, "/approvals");
  assert.deepEqual(pick(at(find(b, "a2"), "buttons"), "label", "action"), [
    ["Approve", "approve"],
    ["Decline", "decline"],
  ]);
  assert.equal(list(at(find(b, "a2-lines"), "rows")).length, 3);
  assert.deepEqual(pick(at(find(b, "a2-becomes-stat"), "items"), "value"), [5, 3, 108]);
  assert.equal(at(find(b, "x4"), "badge", "text"), "declined");
  const only = await drawn({ read: { approvals: () => waiting } }, "/approvals?which=requests");
  assert.deepEqual([find(only, "a2") !== undefined, find(only, "o214") !== undefined], [true, false]);
});

test("a yes the seat rule refused shows on the card and changes nothing", async () => {
  const refused: Approvals = {
    ...waiting,
    waiting: waiting.waiting.map((w) => (w.kind === "request" ? { ...w, refused: "Lead hand: Ben Okafor already holds a seat on Tue 15 Dec." } : w)),
  };
  const b = await drawn({ read: { approvals: () => refused } }, "/approvals");
  assert.equal(at(find(b, "a2-refused"), "markdown"), "**Not approved, nothing changed.** Lead hand: Ben Okafor already holds a seat on Tue 15 Dec.");
});
