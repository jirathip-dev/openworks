import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, type Openworks } from "../src/index.ts";
import type { DailyReport } from "../src/screens/reports.ts";

const design = new URL("../../docs/design/default-screens/screens/", import.meta.url);
const fixture = (state: string) => JSON.parse(readFileSync(new URL(`report.${state}.json`, design), "utf8"));
const drawn = async (o: Openworks) => {
  const b: Block = await openworks(o).screen("/reports");
  if (b.type !== "screen") throw new Error(`drew a ${b.type}`);
  return b;
};
const photo = (id: string, name: string, label: string) => ({
  id,
  name,
  src: `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240"><rect width="320" height="240" fill="#8a8f96"/><path d="M0 190 L90 120 L150 170 L220 100 L320 180 L320 240 L0 240Z" fill="#6c7179"/><text x="16" y="34" font-family="sans-serif" font-size="20" fill="#ffffff">${label}</text></svg>`)}`,
});
const empty: DailyReport = { jobs: [], job: null, day: "2026-12-01", condition: null, positions: [], people: [], rows: [], planned: 0, photos: [], done: "", issues: [], safe: false, earlier: [] };
const filled: DailyReport = {
  jobs: ["Install, Bay 4", "Strip-out, Block A", "Inspection, Library"],
  job: "Install, Bay 4",
  day: "2026-12-01",
  condition: "rain",
  positions: ["Rigger", "Helper"],
  people: ["Ana Silva", "Ben Okafor", "Lena Kovac", "Sam Ito"],
  rows: [
    { id: "p1", position: "Rigger", planned: 8, worked: 8, worker: "Ana Silva" },
    { id: "p2", position: "Rigger", planned: 8, worked: 8, worker: "Ben Okafor" },
    { id: "p3", position: "Helper", planned: null, worked: 6.5, worker: "Lena Kovac" },
  ],
  planned: 2,
  photos: [photo("f1", "north-wall.jpg", "North wall"), photo("f2", "frames.jpg", "Frames")],
  done: "Fixed the last two frames on the north wall.",
  issues: [{ id: "i1", text: "Rain 10:00 to 11:30", by: "Ana Silva", on: "1 Dec", done: false }],
  safe: true,
  earlier: [
    { id: "r881", day: "2026-11-30", job: "Install, Bay 4", status: "approved" },
    { id: "r874", day: "2026-11-27", job: "Install, Bay 4", status: "returned" },
    { id: "r866", day: "2026-11-26", job: "Prep, Bay 4", status: "approved" },
  ],
};
const unslotted = (b: Block) => {
  if (b.id !== "pack-report" || b.type !== "section") return b;
  const { footer: _, ...rest } = b;
  return rest;
};

test("a new day's report keeps the approved head, photos, earlier reports and empty lists", async () => {
  const want = fixture("empty");
  const got = await drawn({ read: { reports: () => empty } });
  for (const id of ["nav", "report-head", "conditions", "report-photos", "earlier"]) {
    assert.deepEqual(got.blocks?.find((b) => b.id === id), want.blocks.find((b: Block) => b.id === id), id);
  }
  assert.deepEqual(got.blocks?.map((b) => b.id), ["nav", "report-head", "conditions", "people", "report-photos", "report-body", "report-issues", "report-safe", "send", "earlier"]);
});

test("a written report fills its pack's end-of-day slot", async () => {
  const want = fixture("filled");
  const pack = want.blocks.find((b: Block) => b.id === "pack-report");
  const got = await drawn({ shell: () => ({ org: "Northgate Works", waiting: 3 }), read: { reports: async () => filled }, slots: { "pack-report": [{ pack: "Example pack", blocks: pack.blocks }] } });
  assert.deepEqual(got.blocks?.find((b) => b.id === "pack-report"), unslotted(pack));
});

test("with no pack installed the report has no pack section", async () => {
  const got = await drawn({ read: { reports: () => filled } });
  assert.equal(got.blocks?.some((b) => b.id === "pack-report"), false);
  assert.equal(got.blocks?.at(-1)?.id, "earlier");
});

test("a host's own report screen wins over the default", async () => {
  const got = await drawn({ read: { reports: () => filled }, screens: { reports: () => ({ blocks: [] }) } });
  assert.deepEqual(got.blocks?.map((b) => b.id), ["nav"]);
});

const planned: DailyReport = {
  ...filled,
  plan: {
    tasks: [
      { id: "t1", name: "Fix frames, north wall", starts: "2026-11-29", ends: "2026-11-30", planned: "2 days late", note: "Two frames left." },
      { id: "t2", name: "Board, north wall", starts: "2026-12-02", ends: "2026-12-03", planned: "Tomorrow", note: "" },
      { id: "t3", name: "Fit doors, Bay 4", starts: "2026-12-07", ends: "2026-12-08", planned: "In 6 days", note: null },
    ],
    note: "Crane booked 08:00 to 10:00.",
  },
};
const tomorrow = async (r: DailyReport) => {
  const plan = (await drawn({ read: { reports: () => r } })).blocks?.find((b) => b.id === "tomorrow");
  if (plan?.type !== "section") throw new Error("no Tomorrow plan section");
  return plan;
};

test("each planned task's note is drawn inside its task and the plan's note apart under the list", async () => {
  const plan = await tomorrow(planned);
  assert.deepEqual(plan.blocks.map((b) => b.id), ["plan-tasks", "plan-note"]);
  const [tasks, note] = plan.blocks;
  if (tasks.type !== "section" || note.type !== "form") throw new Error("the plan is not a task list and a note");
  assert.deepEqual(
    tasks.blocks.map((b) => (b.type === "config" ? b.fields.map((f) => [f.name, "value" in f ? f.value : undefined, f.show ?? null]) : b.type)),
    [
      [["plan-t1", true, null], ["note-t1", "Two frames left.", { get: "plan-t1" }]],
      [["plan-t2", true, null], ["note-t2", "", { get: "plan-t2" }]],
      [["plan-t3", false, null], ["note-t3", "", { get: "plan-t3" }]],
    ],
  );
  assert.deepEqual(note.fields.map((f) => [f.name, "value" in f ? f.value : undefined]), [["plan-note", "Crane booked 08:00 to 10:00."]]);
});

test("a planned task shows when it is planned from the report's work day with its days", async () => {
  const plan = await tomorrow(planned);
  const tasks = plan.blocks[0];
  if (tasks.type !== "section") throw new Error("no task list");
  assert.deepEqual(
    tasks.blocks.map((b) => (b.type === "config" ? b.fields[0].doc : null)),
    ["2 days late · planned Sun 29 Nov to Mon 30 Nov", "Tomorrow · Wed 2 Dec", "In 6 days · Mon 7 Dec"],
  );
  assert.equal(plan.footer, "Tick the job's tasks to work next. Planned counts from this report's work day, Tue 1 Dec.");
});

test("a job with no tasks says so in place of the list, and a report with no plan draws none", async () => {
  const plan = await tomorrow({ ...filled, plan: { tasks: [], note: "" } });
  const tasks = plan.blocks[0];
  assert.deepEqual(tasks.type === "section" ? tasks.blocks : null, [{ type: "text", id: "plan-none", markdown: "This job has no tasks yet; add them in the planner." }]);
  const got = await drawn({ read: { reports: () => filled } });
  assert.equal(got.blocks?.some((b) => b.id === "tomorrow"), false);
});
