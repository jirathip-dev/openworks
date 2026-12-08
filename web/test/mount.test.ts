import assert from "node:assert/strict";
import { test } from "node:test";
import type { Action, Block } from "@jirathip-dev/blocks";
import { local } from "@jirathip-dev/blocks/shell";
import { openworks, type Openworks } from "../src/index.ts";
import type { OpenSeat, Required, SeatDocuments } from "../src/documents.ts";
import { destinations } from "../src/shell.ts";
import type { Job, Plan } from "../src/screens/planner.ts";
import type { DailyReport } from "../src/screens/reports.ts";
import type { Request } from "../src/screens/requests.ts";

const job: Job = { id: "j1", title: "Install, Bay 4", project: "Harbour depot refit", site: "Bay 4", crew: "ca", start: "2026-12-14", end: "2026-12-18", status: "planned", done: 0 };
const ana: SeatDocuments = { seat: "s1", title: "Lead", worker: "w1", name: "Ana Silva", chip: "valid", write: true, needed: [], other: [] };
const ben: SeatDocuments = { seat: "s2", title: "Rigger", worker: "w2", name: "Ben Okafor", chip: "not_valid", write: true, needed: [{ key: "rigging", type: "Rigging", held: null }], other: [] };
const open: OpenSeat = {
  seat: "s3",
  title: "Rigger",
  needs: ["Rigging"],
  candidates: [
    { worker: "w5", name: "Marco Bianchi", crew: "Crew B", chip: "valid", reasons: [] },
    { worker: "w7", name: "Tomás Reyes", crew: "Crew C", chip: "expiring", reasons: [{ type: "Working at height", standing: "during", expires: "2026-12-16" }] },
  ],
};
const required: Required = { write: true, titles: ["Lead", "Rigger"], types: [{ key: "rigging", name: "Rigging", retired: false }], needs: [{ title: "Rigger", type: "rigging" }] };
const plan: Plan = {
  from: "2026-12-07",
  to: "2026-12-20",
  off: [],
  crews: [{ id: "ca", name: "Crew A", lead: "Ana Silva", size: 4 }],
  sites: ["Bay 4"],
  jobs: [job],
  open: { job, stage: "plan", equipment: [], reports: 0, planned: 0, hours: [], required, documents: { zone: "+07:00", seats: [ana, ben, open] } },
};
const request: Request = {
  id: "q41",
  jobs: ["Install, Bay 4"],
  job: "Install, Bay 4",
  run: ["2026-12-14"],
  days: ["2026-12-14"],
  status: "draft",
  by: "Ana Silva",
  lines: [{ id: "l3", position: "Rigger", heads: 1, hours: 8, worker: null }],
  positions: ["Rigger"],
  people: ["Sam Ito"],
  issues: [],
  mine: [],
};
const report: DailyReport = {
  jobs: ["Install, Bay 4"],
  job: "Install, Bay 4",
  day: "2026-12-14",
  condition: null,
  positions: ["Rigger"],
  people: ["Sam Ito"],
  rows: [{ id: "a2", position: "Rigger", planned: 8, worked: 8, worker: "Ben Okafor", team: "Crew A" }],
  planned: 1,
  photos: [],
  done: "",
  issues: [],
  safe: true,
  earlier: [],
};

const company = (sent: Action[]): Openworks => ({
  shell: () => ({ org: "Northgate Works", waiting: 0 }),
  read: { planner: () => plan, requests: () => request, reports: () => report },
  act: (a) => (sent.push(a), {}),
});

const opened = (source: ReturnType<typeof local>, path: string) => new Promise<Block>((done) => source.open(path, done));

type Tree = { [k: string]: unknown };
const tree = (v: unknown): v is Tree => typeof v === "object" && v !== null;
const all = (v: unknown): Tree[] => {
  if (Array.isArray(v)) return v.flatMap(all);
  return tree(v) ? [v, ...Object.values(v).flatMap(all)] : [];
};
const boxes = (b: Block) => all(b.type === "modal" ? b.blocks : b).filter((x) => x["type"] === "modal");
const taps = (b: Block) => all(b).flatMap((x) => [x["tap"]].filter(tree));

const served = [...destinations.map((d) => `/${d.id}`), "/planner/job/j1", "/requests/q41"];

test("mount draws every screen with no box open, and each box's opener opens that box, not Today", async () => {
  const sent: Action[] = [];
  const source = local(openworks(company(sent)));
  const seen: string[] = [];
  const walk = async (path: string): Promise<void> => {
    const b = await opened(source, path);
    assert.deepEqual(boxes(b), [], `a box is open at ${path}`);
    for (const tap of taps(b)) {
      if (typeof tap["sheet"] === "string") {
        const box = await opened(source, tap["sheet"]);
        assert.equal(box.type, "modal", `${path}'s sheet ${tap["sheet"]} drew a ${box.type} ${box.id}`);
        seen.push(String(box.id));
        await walk(tap["sheet"]);
      }
    }
  };
  for (const path of served) {
    const page = await opened(source, path);
    assert.equal(page.type, "screen", path);
    await walk(path);
  }
  assert.deepEqual([...new Set(seen)].sort(), ["assign-s3", "documents-w1", "documents-w2", "required-box", "why-s3-w7"]);
});

test("a box's actions reach the screen it was opened from", async () => {
  const sent: Action[] = [];
  const source = local(openworks(company(sent)));
  const page = await opened(source, "/planner/job/j1");
  const seat = taps(page).find((t) => all(page).some((x) => x["id"] === "s3" && x["tap"] === t));
  const at = String(seat?.["sheet"]);
  const picker = await opened(source, at);
  assert.equal(picker.id, "assign-s3");
  await source.act(at, { action: "seat-people", screen: "planner-job", block: "candidates-s3", values: { rows: ["w5"] } });
  assert.deepEqual(
    sent.map((a) => [a.action, a.values]),
    [["seat-person", { seat: "s3", worker: "w5" }]],
  );
});

test("a row's box opens at its own path and is the only box there", async () => {
  const source = local(openworks(company([])));
  for (const [path, line] of [["/requests/q41", "l3"], ["/reports", "a2"]] as const) {
    const answer = await source.act(path, { action: "line", screen: "request", values: { line } });
    const b = await opened(source, String(answer.open));
    assert.deepEqual(
      boxes(b).map((x) => x["id"]),
      [`line-${line}`],
      path,
    );
  }
});
