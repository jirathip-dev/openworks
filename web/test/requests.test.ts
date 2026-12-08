import assert from "node:assert/strict";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, type Openworks } from "../src/index.ts";
import type { Approvals } from "../src/screens/approvals.ts";
import type { CrewRow, DailyReport } from "../src/screens/reports.ts";
import type { Issue, Line, Request } from "../src/screens/requests.ts";

const lines: Line[] = [
  { id: "l1", position: "Rigger", heads: 1, hours: 8, worker: "Ana Silva", team: "Crew A", marked: true },
  { id: "l3", position: "Rigger", heads: 1, hours: 8, worker: null },
  { id: "l6", position: "Helper", heads: 1, hours: 8, worker: "Lena Kovac", team: "Crew B" },
  { id: "l2", position: "Rigger", heads: 1, hours: 8, worker: "Ben Okafor", team: "Crew A" },
  { id: "l9", position: "Driver", heads: 1, hours: 4, worker: null },
];
const issues: Issue[] = [
  { id: "i1", text: "Need a crane on Tue 15", by: "Ana Silva", on: "7 Dec", done: false },
  { id: "i2", text: "Short 2 riggers", by: "Ana Silva", on: "7 Dec", done: false },
  { id: "i3", text: "Gate code", by: "Ana Silva", on: "8 Dec", done: true },
];
const mark = { column: "Ticket", toggle: "Ticket needed · Example pack" };
const draft: Request = {
  id: "q41",
  jobs: ["Install, Bay 4", "Strip-out, Block A"],
  job: "Install, Bay 4",
  run: ["2026-12-14", "2026-12-15", "2026-12-16", "2026-12-17"],
  days: ["2026-12-14", "2026-12-15", "2026-12-17"],
  status: "draft",
  by: "Ana Silva",
  lines,
  positions: ["Rigger", "Helper", "Driver"],
  people: ["Sam Ito", "Mia Chen"],
  issues,
  bulk: { count: 5, position: "Rigger", hours: 8 },
  mark,
  mine: [{ id: "q41", job: "Install, Bay 4", when: "Mon 14 to Thu 17 Dec", people: 5, status: "draft", issues: 2 }],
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
const people = (table: unknown) => list(at(table, "rows")).filter((r) => !at(r, "group"));
const groups = (table: unknown) => list(at(table, "rows")).filter((r) => at(r, "group")).map((r) => at(r, "cells", "position"));
const summed = (table: unknown, column: string) => people(table).reduce<number>((n, r) => n + Number(at(r, "cells", column) ?? 0), 0);

test("the crew plan draws its crew as one table by position, named rows first, with a bulk add and a Total", async () => {
  const b = await asked(draft);
  assert.equal(at(b, "title"), "Crew plan");
  const rail = list(at(find(b, "nav"), "groups", 0, "links")).find((l) => at(l, "href") === "#requests");
  assert.deepEqual([at(rail, "label"), at(rail, "current")], ["Manpower requests", true]);
  assert.deepEqual(pick(at(find(b, "plan-bulk"), "fields"), "name", "value"), [["count", "5"], ["position", "Rigger"], ["hours", "8"]]);
  assert.equal(at(find(b, "plan-bulk-add"), "style"), "primary");
  assert.equal(at(find(b, "plan-bulk-add"), "label"), "Add 5 × Rigger · 8 h");
  const table = find(b, "plan-table");
  assert.deepEqual(pick(at(table, "columns"), "label", "total"), [["Position", undefined], ["Count", "sum"], ["Hours a day", "sum"], ["Name", undefined], ["Ticket", undefined]]);
  assert.deepEqual(groups(table), ["Rigger", "Helper", "Driver"]);
  assert.deepEqual(pick(people(table), "id"), ["l1", "l2", "l3", "l6", "l9"]);
  assert.deepEqual(at(people(table)[2], "cells"), { position: "Rigger", count: 1, hours: 8, name: { text: "＋ name", tone: "info" } });
  assert.deepEqual([summed(table, "count"), summed(table, "hours")], [5, 36]);
  assert.deepEqual(at(find(b, "plan-by"), "selected"), ["position"]);
  assert.equal(all(b).some((x) => at(x, "id") === "request-note"), false);
  assert.deepEqual(buttons(b), ["Add 5 × Rigger · 8 h", "Send for approval", "Discard draft"]);
});

test("grouping by team gives the same people and totals, unnamed rows under No team last", async () => {
  const byPosition = find(await asked(draft), "plan-table");
  const byTeam = find(await asked({ ...draft, group: "team" }), "plan-table");
  assert.deepEqual(groups(byTeam), ["Crew A", "Crew B", "No team"]);
  assert.deepEqual(pick(people(byTeam), "id"), ["l1", "l2", "l6", "l3", "l9"]);
  assert.deepEqual(new Set(pick(people(byTeam), "id")), new Set(pick(people(byPosition), "id")));
  for (const column of ["count", "hours"]) assert.equal(summed(byTeam, column), summed(byPosition, column), column);
});

test("a bulk add just made shows what was added with Undo", async () => {
  const b = await asked({ ...draft, added: { count: 3, position: "Rigger", hours: 8 } });
  assert.equal(at(find(b, "plan-added"), "title"), "Added 3 × Rigger · 8 h a day");
  assert.equal(at(find(b, "plan-undo"), "action"), "lines-undo");
});

test("tapping an unnamed row opens Add a name with its position and hours kept, and a named row opens its position and hours", async () => {
  const o: Openworks = { read: { requests: () => draft } };
  const tap = at(people(find(await drawn(o, "/requests/q41"), "plan-table"))[2], "tap");
  assert.deepEqual(tap, { action: "line", values: { line: "l3" } });
  const answer = await openworks(o).act({ screen: "request", action: "line", values: { line: "l3" } }, "/requests/q41");
  assert.deepEqual(answer, { open: "/requests/q41?which=l3" });
  const sheet = find(await drawn(o, answer.open ?? ""), "line-l3");
  assert.equal(at(sheet, "title"), "Add a name");
  assert.equal(at(find(sheet, "line-l3-line"), "markdown"), "**Rigger · 8 h a day**");
  assert.deepEqual(pick(at(find(sheet, "line-l3-form"), "fields"), "name", "options"), [["worker", ["Sam Ito", "Mia Chen"]]]);
  assert.deepEqual(at(sheet, "done"), { label: "Add name", action: "line-name", values: { line: "l3" } });
  assert.equal(at(find(sheet, "line-l3-remove"), "confirm", "message"), "Rigger · 8 h a day");
  const named = find(await asked(draft, "/requests/q41?which=l1"), "line-l1");
  assert.deepEqual(pick(at(find(named, "line-l1-form"), "fields"), "name", "value"), [["line-position", "Rigger"], ["line-hours", "8"], ["mark", true]]);
});

test("the plan's issues are tick boxes with who and when, a new issue line under them, or No issues.", async () => {
  const b = await asked(draft);
  assert.deepEqual(pick(at(find(b, "request-issue-list"), "fields"), "label", "doc", "value"), [
    ["Need a crane on Tue 15", "Ana Silva · 7 Dec", false],
    ["Short 2 riggers", "Ana Silva · 7 Dec", false],
    ["Gate code", "Ana Silva · 8 Dec", true],
  ]);
  assert.equal(at(find(b, "request-issue-new"), "submit", "action"), "issue-add");
  assert.equal(at(find(b, "mine-rows"), "rows", 0, "subtitle"), "Mon 14 to Thu 17 Dec · 5 people · 2 open issues");
  const empty = await asked({ ...draft, lines: [], issues: [] });
  assert.equal(at(find(empty, "request-issue-none"), "markdown"), "No issues.");
  assert.equal(at(find(empty, "plan-table"), "empty"), "No one yet.");
  assert.equal(find(empty, "plan-by"), undefined);
});

test("a failed save says so in one line at the top", async () => {
  const b = await asked({ ...draft, failed: "no connection." });
  assert.deepEqual(at(b, "blocks", 1), { type: "text", id: "save-failed", markdown: "**Not saved:** no connection.", tone: "bad" });
});

test("a sent plan can be changed and sent again or withdrawn, a declined one sent again", async () => {
  const sent = await asked({ ...draft, status: "submitted", sent: "Priya Nair" });
  assert.equal(at(sent, "actions"), undefined);
  assert.equal(at(find(sent, "state"), "markdown"), "**Waiting** · sent to Priya Nair");
  assert.deepEqual(buttons(sent), ["Add 5 × Rigger · 8 h", "Save and send again", "Withdraw"]);
  const declined = await asked({ ...draft, status: "declined", decided: { by: "Priya Nair", when: "Tue 8 Dec", note: "Only two helpers free." } });
  assert.equal(at(find(declined, "state"), "markdown"), "**Declined** · Priya Nair: Only two helpers free.");
  assert.deepEqual(buttons(declined), ["Add 5 × Rigger · 8 h", "Send again"]);
});

test("an approved plan is read only: its table with no taps and its open issues", async () => {
  const b = await asked({ ...draft, status: "approved", decided: { by: "Priya Nair", when: "Tue 8 Dec", note: "" } }, "/requests/q41?which=l3");
  assert.equal(all(b).filter((x) => ["form", "chips", "config", "modal"].includes(String(at(x, "type")))).length, 0);
  assert.equal(people(find(b, "plan-table")).some((r) => at(r, "tap") !== undefined), false);
  assert.deepEqual(pick(at(find(b, "request-issues"), "blocks", 1, "rows"), "title"), ["Need a crane on Tue 15", "Short 2 riggers"]);
  assert.deepEqual(buttons(b), ["New plan for this job"]);
});

test("with no pack the table has no mark column, and a pack's blocks fill its request slot", async () => {
  const bare = await asked({ ...draft, mark: undefined }, "/requests/q41?which=l1");
  assert.deepEqual(pick(at(find(bare, "plan-table"), "columns"), "id"), ["position", "count", "hours", "name"]);
  assert.equal(list(at(find(bare, "line-l1-form"), "fields")).length, 2);
  assert.equal(find(bare, "pack-request"), undefined);
  const slotted = await asked(draft, "/requests/q41", { slots: { "pack-request": [{ pack: "Example pack", blocks: [{ type: "text", id: "x", markdown: "x" }] }] } });
  assert.equal(at(find(slotted, "pack-request"), "header"), "Example pack");
});

const rows: CrewRow[] = [
  { id: "a1", position: "Rigger", planned: 8, worked: 7.5, worker: "Ana Silva", team: "Crew A" },
  { id: "a2", position: "Rigger", planned: 8, worked: 8, worker: "Ben Okafor", team: "Crew A", absent: true },
  { id: "a3", position: "Rigger", planned: 8, worked: 8, worker: null },
  { id: "a10", position: "Helper", planned: null, worked: 6, worker: "Mia Chen", team: "Crew B" },
];
const reported: DailyReport = {
  jobs: ["Install, Bay 4"],
  job: "Install, Bay 4",
  day: "2026-12-14",
  condition: "rain",
  positions: ["Rigger", "Helper"],
  people: ["Sam Ito", "Mia Chen"],
  rows,
  planned: 3,
  photos: [],
  done: "Frames on the north wall",
  issues: [
    { id: "i1", text: "Need a crane on Tue 15", by: "Ana Silva", on: "7 Dec", done: false, request: true },
    { id: "i2", text: "Short 2 riggers", by: "Ana Silva", on: "7 Dec", done: true, request: true, error: "Not saved. Tick it again." },
    { id: "i4", text: "Rain 10:00 to 11:30", by: "Ana Silva", on: "14 Dec", done: false },
  ],
  safe: true,
  earlier: [],
};
const report = (r: DailyReport, path = "/reports") => drawn({ read: { reports: () => r } }, path);

test("the daily report's crew table puts Planned and Worked side by side with a Present or Absent chip", async () => {
  const b = await report(reported);
  assert.equal(at(b, "title"), "Daily report · Actual");
  const table = find(b, "people-table");
  assert.deepEqual(pick(at(table, "columns"), "label"), ["Position", "Count", "Planned", "Worked", "Name", "On site"]);
  assert.deepEqual(pick(people(table), "cells"), [
    { position: "Rigger", count: 1, planned: 8, worked: 7.5, name: "Ana Silva", site: { text: "Present", tone: "ok" } },
    { position: "Rigger", count: 1, planned: 8, worked: 0, name: "Ben Okafor", site: { text: "Absent", tone: "bad" } },
    { position: "Rigger", count: 1, planned: 8, worked: 8, name: { text: "＋ name", tone: "info" }, site: { text: "Present", tone: "ok" } },
    { position: "Helper", count: 1, worked: 6, name: "Mia Chen", site: { text: "Present", tone: "ok" } },
  ]);
  const byTeam = find(await report({ ...reported, group: "team" }), "people-table");
  assert.deepEqual(groups(byTeam), ["Crew A", "Crew B", "No team"]);
  for (const column of ["count", "planned", "worked"]) assert.equal(summed(byTeam, column), summed(table, column), column);
  assert.deepEqual([summed(table, "planned"), summed(table, "worked")], [24, 21.5]);
  assert.equal(find(b, "people-fill-card"), undefined);
  assert.equal(find(b, "report-body") && pick(at(find(b, "report-body"), "fields"), "name").join(), "done");
});

test("a report with no crew offers Fill from the plan, and its issues carry the plan's with a Request tag", async () => {
  const b = await report({ ...reported, rows: [] });
  assert.equal(at(find(b, "people-fill-note"), "markdown"), "Plan: 3 people");
  assert.equal(at(find(b, "people-fill"), "action"), "fill");
  assert.equal(at(find(b, "people-table"), "empty"), "No one yet.");
  assert.deepEqual(pick(at(find(b, "report-issue-list"), "fields"), "doc", "value", "error"), [
    ["Request · Ana Silva · 7 Dec", false, undefined],
    ["Request · Ana Silva · 7 Dec", true, "Not saved. Tick it again."],
    ["Ana Silva · 14 Dec", false, undefined],
  ]);
  assert.equal(find(await report({ ...reported, rows: [], planned: 0 }), "people-fill-card"), undefined);
});

test("tapping a report row opens it: on site, worked and name, with Remove", async () => {
  const sheet = find(await report(reported, "/reports?which=a2"), "line-a2");
  assert.equal(at(sheet, "title"), "Ben Okafor");
  assert.equal(at(find(sheet, "line-a2-line"), "markdown"), "**Rigger** · planned 8 h");
  assert.deepEqual(pick(at(find(sheet, "line-a2-form"), "fields"), "name", "value"), [["site", "Absent"], ["line-hours", "0"], ["worker", "Ben Okafor"]]);
  assert.deepEqual(at(sheet, "done"), { label: "Save", action: "line-change", values: { line: "a2" } });
});

const waiting: Approvals = {
  waiting: [
    { kind: "request", id: "q41", title: "Crew plan · Install, Bay 4", subtitle: "Ana Silva · Mon 14, Tue 15, Thu 17 Dec", lines, issues },
    { kind: "report", id: "r881", title: "Daily report · Install, Bay 4", subtitle: "Ana Silva · Mon 14 Dec", rows, done: "Frames on the north wall", issues: reported.issues, photos: [{ id: "p1", name: "a.jpg", src: "" }] },
    { kind: "order", id: "o214", title: "Job order JO-214", subtitle: "Priya Nair", facts: [["Days", "Thu 10 Dec"]] },
  ],
  decided: [{ id: "x4", title: "Crew plan · Library", note: "declined: job moved", when: "Fri", approved: false, kind: "request" }],
  notices: [{ id: "n1", title: "Crew plan of Install, Bay 4", what: "2 open issues: Need a crane on Tue 15; Short 2 riggers", when: "09:12", warn: true }],
};

test("a plan waits in approvals with its crew by position, its open issues as a count and a list, and its notification", async () => {
  const b = await drawn({ read: { approvals: () => waiting } }, "/approvals");
  const card = find(b, "q41");
  assert.deepEqual(at(card, "badge"), { text: "2 open issues", tone: "warn" });
  assert.deepEqual(pick(at(card, "buttons"), "label"), ["Approve", "Decline"]);
  assert.deepEqual(pick(at(find(card, "q41-crew"), "rows"), "cells"), [
    { position: "Rigger", count: 3, hours: 24, named: "Ana Silva, Ben Okafor" },
    { position: "Helper", count: 1, hours: 8, named: "Lena Kovac" },
    { position: "Driver", count: 1, hours: 4, named: "–" },
  ]);
  assert.equal(at(find(card, "q41-issues-label"), "markdown"), "**Issues · 2 open**");
  assert.deepEqual(pick(at(find(card, "q41-issues"), "rows"), "title"), ["Need a crane on Tue 15", "Short 2 riggers"]);
  assert.deepEqual(at(find(b, "n1"), "subtitle"), { text: "2 open issues: Need a crane on Tue 15; Short 2 riggers", tone: "warn" });
  const only = await drawn({ read: { approvals: () => waiting } }, "/approvals?which=requests");
  assert.deepEqual(["q41", "r881", "o214"].map((id) => find(only, id) !== undefined), [true, false, false]);
});

test("a report waits in approvals with its own crew table read only, its open issues, and one line each for work done and photos", async () => {
  const card = find(await drawn({ read: { approvals: () => waiting } }, "/approvals"), "r881");
  assert.deepEqual(at(card, "badge"), { text: "2 open issues", tone: "warn" });
  const table = find(card, "r881-crew");
  assert.deepEqual(pick(at(table, "columns"), "id"), ["position", "count", "planned", "worked", "name", "site"]);
  assert.equal(people(table).some((r) => at(r, "tap") !== undefined), false);
  assert.deepEqual(pick(at(find(card, "r881-issues"), "rows"), "title"), ["Need a crane on Tue 15", "Rain 10:00 to 11:30"]);
  assert.equal(at(find(card, "r881-done"), "markdown"), "**Work done** · Frames on the north wall");
  assert.equal(at(find(card, "r881-photos"), "markdown"), "**Photos** · 1");
});

test("a yes the seat rule refused shows on the card and changes nothing", async () => {
  const refused: Approvals = {
    ...waiting,
    waiting: waiting.waiting.map((w) => (w.kind === "request" ? { ...w, refused: "Lead hand: Ben Okafor already holds a seat on Tue 15 Dec." } : w)),
  };
  const b = await drawn({ read: { approvals: () => refused } }, "/approvals");
  assert.equal(at(find(b, "q41-refused"), "markdown"), "**Not approved, nothing changed.** Lead hand: Ben Okafor already holds a seat on Tue 15 Dec.");
});
