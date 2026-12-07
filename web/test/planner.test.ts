import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, planner, type Openworks } from "../src/index.ts";
import type { Crew, Job, Plan } from "../src/screens/planner.ts";

const fixture = (name: string) => JSON.parse(readFileSync(new URL(`../../docs/design/default-screens/screens/${name}.json`, import.meta.url), "utf8"));
const empty = { org: null, waiting: 0 };
const filled = { org: "Northgate Works", waiting: 3 };
const drawn = (path: string, o: Openworks): Promise<Block> => Promise.resolve(openworks(o).screen(path));
const act = (path: string, o: Openworks, action: string, values: Record<string, unknown>) => Promise.resolve(openworks(o).act({ action, screen: "planner", values }, path));

const crews: Crew[] = [
  { id: "ca", name: "Crew A", lead: "Ana Silva", size: 4 },
  { id: "cb", name: "Crew B", lead: "Tomás Reyes", size: 3 },
  { id: "cc", name: "Crew C", lead: "Mei Tanaka", size: 4 },
  { id: "cd", name: "Crew D", lead: "Kwame Mensah", size: 2 },
];
const job = (id: string, title: string, crew: string | null, start: string, end: string, more: Partial<Job> = {}): Job => ({
  id,
  title,
  project: "Harbour depot refit",
  site: "Bay 4",
  crew,
  start,
  end,
  status: "planned",
  done: 0,
  ...more,
});
const installing = job("b1", "Install, Bay 4", "ca", "2026-11-30", "2026-12-04", { status: "on site", done: 60, mark: "accent" });
const renamed: Record<string, string> = { b2: "1044", b5: "1049" };
const fortnight: Job[] = [
  installing,
  job("b2", "Install, Bay 6", "ca", "2026-12-07", "2026-12-10"),
  job("b3", "Strip-out, Block A", "cb", "2026-11-30", "2026-12-01", { status: "behind", done: 70 }),
  job("b4", "Survey", "cb", "2026-12-02", "2026-12-02"),
  job("b5", "Prep, Block B", "cb", "2026-12-08", "2026-12-10"),
  job("b6", "Inspection, Library", "cc", "2026-12-01", "2026-12-03", { status: "on site", done: 30 }),
  job("b7", "Make good, Level 2", "cc", "2026-12-10", "2026-12-10", { mark: "info" }),
  job("b8", "Handover", "cd", "2026-11-30", "2026-11-30", { status: "done", done: 100 }),
  job("b9", "Snag list", "cd", "2026-12-03", "2026-12-04"),
  job("b10", "Gatehouse repair", null, "2026-12-07", "2026-12-08"),
  job("b11", "Survey, Bay 6", null, "2026-12-12", "2026-12-13"),
];
const later: Job[] = [
  job("j1", "Fit-out, Bay 7", "ca", "2026-12-14", "2026-12-18"),
  job("j2", "Prep, Block C", "cb", "2026-12-14", "2026-12-17"),
  job("j3", "Inspection, Annex", "cc", "2026-12-15", "2026-12-19"),
  job("j4", "Snag list, Bay 4", "cd", "2026-12-16", "2026-12-18"),
  job("j5", "Install, Bay 8", "ca", "2026-12-21", "2026-12-25"),
  job("j6", "Prep, Block D", "cb", "2026-12-21", "2026-12-23"),
  job("j7", "Survey, Annex", "cc", "2026-12-21", "2026-12-21"),
  job("j8", "Make good, Level 3", "ca", "2026-12-29", "2026-12-31"),
  job("j9", "Handover, Bay 6", "cb", "2026-12-30", "2026-12-31"),
];
const window = { from: "2026-11-30", to: "2026-12-13", off: ["2026-12-11"], sites: ["Bay 4", "Bay 6", "Gatehouse"] };
const plan: Plan = { ...window, crews, jobs: [...fortnight, ...later.slice(0, 3)] };
const none: Plan = { ...window, crews: [], sites: [], jobs: [] };
const month: Plan = { ...window, from: "2026-12-01", crews, jobs: [...fortnight.map((j) => ({ ...j, id: renamed[j.id] ?? j.id })), ...later] };
const hours = [
  ...["Ana Silva", "Ben Okafor"].flatMap((person) => ["2026-11-30", "2026-12-01", "2026-12-02"].map((day) => ({ person, day, hours: 8 }))),
  { person: "Lena Kovac", day: "2026-11-30", hours: 8 },
  { person: "Lena Kovac", day: "2026-12-01", hours: 6.5 },
  { person: "Lena Kovac", day: "2026-12-02", hours: 7 },
  { person: "Sam Ito", day: "2026-11-30", hours: 7 },
  { person: "Sam Ito", day: "2026-12-02", hours: 8 },
];
const opened: Plan = {
  ...plan,
  open: { job: { ...installing, id: "1042" }, stage: "site", order: "JO-211", since: "2026-11-30", equipment: ["Lift L-2", "Van V-1"], reports: 3, planned: 160, hours },
};
const table = (id: string, title: string, project: string, site: string, crew: string | null, start: string, end: string, more: Partial<Job> = {}) => ({
  ...job(id, title, crew, start, end, more),
  project,
  site,
});
const listed: Plan = {
  ...window,
  crews,
  jobs: [
    table("1042", "Install, Bay 4", "Harbour depot refit", "Bay 4", "ca", "2026-11-30", "2026-12-04", { status: "on site", done: 60 }),
    table("1044", "Install, Bay 6", "Harbour depot refit", "Bay 6", "ca", "2026-12-07", "2026-12-10"),
    table("1046", "Strip-out, Block A", "Elm Street housing", "Block A", "cb", "2026-11-30", "2026-12-01", { status: "behind", done: 70 }),
    table("1049", "Prep, Block B", "Elm Street housing", "Block B", "cb", "2026-12-08", "2026-12-10"),
    table("1051", "Inspection, Library", "Civic library upgrade", "Main hall", "cc", "2026-12-01", "2026-12-03", { status: "on site", done: 30 }),
    table("1053", "Handover", "Riverside clinic", "Ward wing", "cd", "2026-11-30", "2026-11-30", { status: "done", done: 100 }),
    table("1055", "Gatehouse repair", "Harbour depot refit", "Gatehouse", null, "2026-12-07", "2026-12-08"),
  ],
};
const packJob = fixture("planner-job.filled")
  .blocks.find((b: Block) => b.type === "section" && b.id === "job")
  .blocks.find((b: Block) => b.id === "pack-job");
const { footer: _, ...packSection } = packJob;
const slots: Openworks["slots"] = { "pack-job": [{ pack: "Example pack", blocks: packJob.blocks }] };
const unfooted = (b: Block): Block => JSON.parse(JSON.stringify(b), (k, v) => (v?.id === "pack-job" ? packSection : v));

const cases: [string, string, typeof empty, Plan][] = [
  ["planner-timeline.empty", "/planner", empty, none],
  ["planner-timeline.filled", "/planner", filled, plan],
  ["planner-job.empty", "/planner/new", filled, plan],
  ["planner-job.filled", "/planner/job/1042", filled, opened],
  ["planner-month.empty", "/planner/month", empty, { ...none, from: "2026-12-01" }],
  ["planner-month.filled", "/planner/month/2026-12-09", filled, month],
  ["planner-table.empty", "/planner/table", empty, none],
  ["planner-table.filled", "/planner/table", filled, listed],
];

for (const [name, path, shell, p] of cases) {
  test(`${path} draws the approved ${name} screen`, async () => {
    const asks: unknown[] = [];
    const got = await drawn(path, { shell: () => shell, slots, read: { planner: (at) => (asks.push(planner.asked(at.rest)), p) } });
    assert.deepEqual(got, unfooted(fixture(name)));
    assert.equal(asks.length, 1);
  });
}

test("the planner reads the ask its path names", async () => {
  const asks: unknown[] = [];
  const o: Openworks = { read: { planner: (at) => (asks.push(planner.asked(at.rest)), none) } };
  for (const path of ["/planner", "/planner/new", "/planner/job/1042", "/planner/month", "/planner/month/2026-12-09", "/planner/table"]) await drawn(path, o);
  assert.deepEqual(asks, [
    { view: "timeline" },
    { view: "timeline", panel: "new" },
    { view: "timeline", panel: { job: "1042" } },
    { view: "month" },
    { view: "month", day: "2026-12-09" },
    { view: "table" },
  ]);
});

test("the view chips, New job and a tapped day open the planner's other paths", async () => {
  const o: Openworks = { read: { planner: () => month } };
  assert.deepEqual(await act("/planner", o, "view", { view: ["month"] }), { open: "/planner/month" });
  assert.deepEqual(await act("/planner/month", o, "view", { view: ["table"] }), { open: "/planner/table" });
  assert.deepEqual(await act("/planner/table", o, "view", { view: ["timeline"] }), { open: "/planner" });
  assert.deepEqual(await act("/planner/table", o, "new-job", {}), { open: "/planner/new" });
  assert.deepEqual(await act("/planner/month", o, "pick-day", { row: "7 Dec", column: "Wed" }), { open: "/planner/month/2026-12-09" });
  assert.deepEqual(await act("/planner/month/2026-12-09", o, "pick-day", { row: "30 Nov", column: "Tue" }), { open: "/planner/month/2026-12-01" });
  assert.deepEqual(await act("/planner/month", o, "pick-day", { row: "1 Jan", column: "Wed" }), {});
});

test("the planner's writes go to the host, and a host's own planner keeps them all", async () => {
  const seen: string[] = [];
  const host: Openworks["act"] = (a) => (seen.push(a.action), { toast: { title: a.action } });
  assert.deepEqual(await act("/planner", { read: { planner: () => plan }, act: host }, "schedule", { bar: "b1" }), { toast: { title: "schedule" } });
  const own: Openworks = { read: { planner: () => plan }, act: host, screens: { planner: () => ({ blocks: [] }) } };
  assert.deepEqual(await act("/planner", own, "view", { view: ["month"] }), { toast: { title: "view" } });
  assert.deepEqual(await drawn("/planner/month", own), await drawn("/planner/month", { screens: own.screens }));
  assert.deepEqual(seen, ["schedule", "view"]);
});
