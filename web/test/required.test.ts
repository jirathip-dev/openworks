import assert from "node:assert/strict";
import { test } from "node:test";
import { check, type Block } from "@jirathip-dev/blocks";
import { openworks } from "../src/index.ts";
import type { Required } from "../src/documents.ts";
import type { Job, Plan } from "../src/screens/planner.ts";

const job: Job = { id: "j7", title: "Install, Bay 4", project: "Harbour depot refit", site: "Bay 4", crew: "ca", start: "2026-12-14", end: "2026-12-18", status: "planned", done: 0 };
const type = (key: string, name: string, retired = false) => ({ key, name, retired });
const types = [type("first_aid", "First aid"), type("height", "Working at height"), type("rigging", "Rigging"), type("forklift", "Forklift licence"), type("hot_work", "Hot work permit", true)];
const need = (title: string, t: string) => ({ title, type: t });
const full: Required = { write: true, titles: ["Lead", "Rigger", "Labourer"], types, needs: [need("", "first_aid"), need("", "height"), need("Rigger", "rigging")] };

const drawn = async (required: Required) => {
  const plan: Plan = {
    from: "2026-12-07",
    to: "2026-12-20",
    off: [],
    crews: [{ id: "ca", name: "Crew A", lead: "Ana Silva", size: 4 }],
    sites: ["Bay 4"],
    jobs: [job],
    open: { job, stage: "order", equipment: [], reports: 0, planned: 0, hours: [], required },
  };
  const app = openworks({ read: { planner: () => plan } });
  const b: Block = await app.screen("/planner/job/j7");
  if (b.type !== "screen") throw new Error(`planner drew a ${b.type}`);
  return { ...b, blocks: [...(b.blocks ?? []), await app.screen("/planner/job/j7?box=required-box")] };
};

const find = (blocks: Block[] | null | undefined, id: string): Block | undefined => {
  for (const b of blocks ?? []) {
    if (b.id === id) return b;
    const inner = ("blocks" in b && find(b.blocks, id)) || ("rows" in b && find(b.rows, id));
    if (inner) return inner;
  }
  return undefined;
};

const chips = (blocks: Block[] | null | undefined, id: string) => {
  const c = find(blocks, id);
  return c?.type === "chips" ? { name: c.name, labels: c.options.map((o) => o.label), selected: c.selected } : undefined;
};

test("the job panel lists what every seat needs, each title's types on top, and folds the titles that need nothing more", async () => {
  const screen = await drawn(full);
  assert.deepEqual(check(screen), []);
  const rows = find(screen.blocks, "required-rows");
  assert.deepEqual(rows?.type === "list" && rows.rows, [
    { type: "row", id: "req-all", title: "Every seat", value: "First aid, Working at height" },
    { type: "row", id: "req-Rigger", title: "Rigger", subtitle: "on top of every seat's", value: "Rigging" },
    { type: "row", id: "req-bare", title: "Lead, Labourer", value: "nothing more" },
  ]);
  assert.deepEqual(find(screen.blocks, "required-edit"), { type: "button", id: "required-edit", label: "Set required documents", tap: { sheet: "/planner/job/j7?box=required-box" } });
});

test("the box ticks picked chips in their own case, leaves every seat's types out of a title's, and saves the job's whole set with require", async () => {
  const box = find((await drawn(full)).blocks, "required-box");
  if (box?.type !== "modal") throw new Error("no required box");
  assert.equal(box.title, "Required documents · Install, Bay 4");
  assert.deepEqual(box.done, { label: "Save", action: "require", values: { job: "j7" } });
  assert.deepEqual(chips(box.blocks, "every"), { name: "every", labels: ["✓ First aid", "✓ Working at height", "Rigging", "Forklift licence"], selected: ["first_aid", "height"] });
  assert.deepEqual(chips(box.blocks, "title-rigger"), { name: "title:Rigger", labels: ["✓ Rigging", "Forklift licence"], selected: ["rigging"] });
  const bare = find(box.blocks, "bare-titles");
  assert.deepEqual(bare?.type === "card" && bare.fold, { line: "Lead, Labourer · nothing more" });
  assert.deepEqual(chips(bare?.type === "card" ? bare.blocks : [], "title-labourer"), { name: "title:Labourer", labels: ["Rigging", "Forklift licence"], selected: [] });
});

test("a retired type a job still requires shows ticked as retired so it can be unticked, and is offered nowhere else", async () => {
  const box = find((await drawn({ ...full, needs: [...full.needs, need("Rigger", "hot_work")] })).blocks, "required-box");
  const blocks = box?.type === "modal" ? box.blocks : [];
  assert.deepEqual(chips(blocks, "title-rigger")?.labels, ["✓ Rigging", "Forklift licence", "✓ Hot work permit (retired)"]);
  assert.deepEqual(chips(blocks, "every")?.labels, ["✓ First aid", "✓ Working at height", "Rigging", "Forklift licence"]);
});

test("a job with nothing required says every seat reads valid and makes Set required documents the main button", async () => {
  const screen = await drawn({ ...full, needs: [] });
  const section = find(screen.blocks, "required");
  assert.deepEqual(section?.type === "section" && section.blocks, [
    { type: "text", id: "required-none", markdown: "This job requires no documents, so every seat reads valid. Set some to have the crew's papers checked against the job's days." },
    { type: "button", id: "required-edit", label: "Set required documents", tap: { sheet: "/planner/job/j7?box=required-box" }, style: "primary" },
  ]);
  const box = find(screen.blocks, "required-box");
  const bare = find(box?.type === "modal" ? box.blocks : [], "bare-titles");
  assert.deepEqual(bare?.type === "card" && bare.fold, { line: "Lead, Rigger, Labourer · nothing more" });
});

test("someone who may not plan the job sees the required documents without the button or the box", async () => {
  const screen = await drawn({ ...full, write: false });
  assert.deepEqual([find(screen.blocks, "required-rows")?.id, find(screen.blocks, "required-edit"), find(screen.blocks, "required-box")], ["required-rows", undefined, undefined]);
});
