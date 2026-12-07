import assert from "node:assert/strict";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks } from "../src/index.ts";
import type { Opened, Plan } from "../src/screens/planner.ts";

type Seat = NonNullable<Opened["documents"]>["seats"][number];
type Held = NonNullable<Seat["needed"][number]["held"]>;

const held = (id: string, type: string, standing: Held["standing"], expires: string, earlier: Held["earlier"] = []): Held => ({ id, type, file: `${id}.pdf`, standing, added: "2024-12-02", expires, earlier });
const old = (id: string, by: string, at: string) => ({ id, file: `${id}.pdf`, added: "2022-11-30", expires: "2024-12-01", replacedBy: by, replacedAt: at });

const ben: Seat = {
  seat: "s2",
  title: "Rigger",
  worker: "w2",
  name: "Ben Okafor",
  chip: "not_valid",
  write: true,
  needed: [
    { key: "first_aid", type: "First aid", held: held("d21", "First aid", "valid", "2029-03-10") },
    { key: "height", type: "Working at height", held: held("d33", "Working at height", "before", "2026-12-11", [old("d32", "Ana Silva", "2024-12-02"), old("d31", "Tomás Reyes", "2022-11-30")]) },
    { key: "rigging", type: "Rigging", held: null },
  ],
  other: [held("d41", "Forklift licence", "valid", "2030-06-02"), held("d42", "Driving licence", "valid", "2030-01-20", [old("d40", "Tomás Reyes", "2026-01-20")])],
};

const ana: Seat = { seat: "s1", title: "Lead", worker: "w1", name: "Ana Silva", chip: "valid", write: true, needed: [{ key: "first_aid", type: "First aid", held: held("d11", "First aid", "valid", "2028-05-04") }], other: [held("d14", "Supervisor course", "valid", "2029-01-01")] };

const lena: Seat = { seat: "s3", title: "Labourer", worker: "w3", name: "Lena Kovac", chip: "expiring", write: true, needed: [{ key: "first_aid", type: "First aid", held: held("d51", "First aid", "during", "2026-12-16") }], other: [] };

const job: Plan["jobs"][number] = { id: "j1", title: "Install, Bay 4", project: "Harbour depot refit", site: "Bay 4", crew: "ca", start: "2026-12-14", end: "2026-12-18", status: "planned", done: 0 };

const plan = (seats: Seat[]): Plan => ({
  from: "2026-12-07",
  to: "2026-12-20",
  off: [],
  crews: [{ id: "ca", name: "Crew A", lead: "Ana Silva", size: 4 }],
  sites: ["Bay 4"],
  jobs: [job],
  open: { job, stage: "plan", equipment: [], reports: 0, planned: 0, hours: [], documents: { zone: "+07:00", seats } },
});

const drawn = async (seats: Seat[]) => {
  const b: Block = await openworks({ read: { planner: () => plan(seats) } }).screen("/planner/job/j1");
  return b.type === "screen" ? (b.blocks ?? []) : [];
};

const find = (blocks: Block[] | null | undefined, id: string): Block | undefined => {
  for (const b of blocks ?? []) {
    if (b.id === id) return b;
    const inner = ("blocks" in b && find(b.blocks, id)) || ("rows" in b && find(b.rows, id));
    if (inner) return inner;
  }
  return undefined;
};

const ids = (blocks: Block[] | null | undefined) => (blocks ?? []).map((b) => b.id);

const labels = (b: Block | undefined): string[] => {
  if (!b) return [];
  const kids = [..."buttons" in b ? (b.buttons ?? []) : [], ..."blocks" in b ? (b.blocks ?? []) : []];
  return [...(b.type === "button" ? [`${b.label} ${b.action}`] : []), ...kids.flatMap(labels)];
};

const modal = (blocks: Block[], id: string) => {
  const m = find(blocks, id);
  if (m?.type !== "modal") throw new Error(`no popover ${id}`);
  return m;
};

test("both chips open the popover: the required types first, then Other documents (N)", async () => {
  const blocks = await drawn([ana, ben]);
  const rows = find(blocks, "seat-rows");
  assert.deepEqual(rows?.type === "list" && rows.rows, [
    { type: "row", id: "s1", title: "Ana Silva", subtitle: "Lead", badge: { text: "valid", tone: "ok" }, tap: { sheet: "documents-w1" }, accessory: "chevron" },
    { type: "row", id: "s2", title: "Ben Okafor", subtitle: "Rigger", badge: { text: "not valid", tone: "bad" }, tap: { sheet: "documents-w2" }, accessory: "chevron" },
  ]);
  assert.deepEqual(ids(modal(blocks, "documents-w1").blocks), ["required-head", "need-first_aid", "other-head", "other-d14"]);
  const popover = modal(blocks, "documents-w2");
  assert.deepEqual(ids(popover.blocks), ["required-head", "need-first_aid", "need-height", "need-rigging", "other-head", "other-d41", "other-d42"]);
  assert.deepEqual(find(popover.blocks, "other-head"), { type: "text", id: "other-head", markdown: "**Other documents (2)**" });
  assert.equal(popover.message, "Rigger on Install, Bay 4. Not valid: Working at height expires Fri 11 Dec, before the job starts; Rigging missing. Checked against the job's days, Mon 14 Dec to Fri 18 Dec 2026, UTC+07:00.");
});

test("a required type shows View and Replace when held, Upload when missing, and its Earlier versions with who replaced it and when; other documents View only", async () => {
  const popover = modal(await drawn([ben]), "documents-w2");
  const card = (id: string) => find(popover.blocks, id);
  const height = card("need-height");
  assert.deepEqual(height?.type === "card" && [height.badge, height.subtitle], [{ text: "expires before job", tone: "bad" }, { text: "d33.pdf · added 2 Dec 2024 · expires Fri 11 Dec, before the job starts", tone: "bad" }]);
  assert.deepEqual(labels(height), ["View document-view", "Replace document-replace", "View document-view", "View document-view"]);
  const earlier = card("earlier-d33");
  assert.deepEqual(earlier?.type === "card" && [earlier.fold, earlier.blocks?.map((v) => v.type === "card" && [v.title, v.subtitle])], [
    { line: "Earlier versions (2)" },
    [
      ["Replaced by Ana Silva, 2 Dec 2024", "d32.pdf · added 30 Nov 2022 · expired 1 Dec 2024"],
      ["Replaced by Tomás Reyes, 30 Nov 2022", "d31.pdf · added 30 Nov 2022 · expired 1 Dec 2024"],
    ],
  ]);
  const view = (id: string) => [{ type: "button", id: `view-${id}`, label: "View", action: "document-view", values: { document: id } }];
  assert.deepEqual(earlier?.type === "card" && earlier.blocks?.map((v) => v.type === "card" && v.buttons), [view("d32"), view("d31")]);
  const rigging = card("need-rigging");
  assert.deepEqual(rigging?.type === "card" && rigging.buttons, [{ type: "button", id: "upload-rigging", label: "Upload", action: "document-upload", values: { worker: "w2", type: "rigging" }, style: "primary" }]);
  assert.deepEqual([labels(card("other-d41")), labels(card("other-d42"))], [["View document-view"], ["View document-view", "View document-view"]]);
});

test("a member without the documents right sees View only, and a missing type says who can upload it", async () => {
  const blocks = await drawn([ana, ben].map((s) => ({ ...s, write: false })));
  const every = [...labels(modal(blocks, "documents-w1")), ...labels(modal(blocks, "documents-w2"))];
  assert.equal(every.length, 9);
  assert.deepEqual(new Set(every), new Set(["View document-view"]));
  const rigging = find(modal(blocks, "documents-w2").blocks, "need-rigging");
  assert.deepEqual(rigging?.type === "card" && rigging.subtitle, { text: "No document yet. Someone with the documents right can upload it.", tone: "bad" });
});

test("a document that runs out during the job draws the amber chip and names its day", async () => {
  const blocks = await drawn([lena]);
  const row = find(blocks, "s3");
  assert.deepEqual(row?.type === "row" && row.badge, { text: "expires during job", tone: "warn" });
  assert.equal(modal(blocks, "documents-w3").message, "Labourer on Install, Bay 4. Expires during the job: First aid on Wed 16 Dec. Checked against the job's days, Mon 14 Dec to Fri 18 Dec 2026, UTC+07:00.");
  const card = find(modal(blocks, "documents-w3").blocks, "need-first_aid");
  assert.deepEqual(card?.type === "card" && card.badge, { text: "expires during job", tone: "warn" });
});

test("a document's number shows masked to its last 4 characters with its issue date, in the card and its earlier versions", async () => {
  const numbered = { ...held("d33", "Working at height", "before", "2026-12-11", [{ ...old("d32", "Ana Silva", "2024-12-02"), number: "WAH-20221130", issued: "2022-11-28" }]), number: "WAH-20241202", issued: "2024-11-29" };
  const short = { ...held("d41", "Forklift licence", "valid", "2030-06-02"), number: "F12" };
  const popover = modal(await drawn([{ ...ben, needed: [{ key: "height", type: "Working at height", held: numbered }], other: [short] }]), "documents-w2");
  const subtitle = (id: string) => {
    const b = find(popover.blocks, id);
    return b?.type === "card" ? b.subtitle : undefined;
  };
  assert.deepEqual(subtitle("need-height"), { text: "d33.pdf · No. ••••1202 · issued 29 Nov 2024 · added 2 Dec 2024 · expires Fri 11 Dec, before the job starts", tone: "bad" });
  assert.equal(subtitle("version-d32"), "d32.pdf · No. ••••1130 · issued 28 Nov 2022 · added 30 Nov 2022 · expired 1 Dec 2024");
  assert.equal(subtitle("other-d41"), "d41.pdf · No. •••• · added 2 Dec 2024 · expires 2 Jun 2030");
  assert.ok(!JSON.stringify(popover).includes("WAH-"));
});

test("a linked file shows as linked file and its View opens the link, in the card and its earlier versions; Replace uploads over it", async () => {
  const url = "https://files.example/w2/height.pdf";
  const linked = { ...held("d33", "Working at height", "before", "2026-12-11", [{ ...old("d32", "Ana Silva", "2024-12-02"), link: "https://files.example/w2/height-2022.pdf" }]), link: url };
  const popover = modal(await drawn([{ ...ben, needed: [{ key: "height", type: "Working at height", held: linked }], other: [] }]), "documents-w2");
  const card = find(popover.blocks, "need-height");
  assert.deepEqual(card?.type === "card" && card.subtitle, { text: "linked file · added 2 Dec 2024 · expires Fri 11 Dec, before the job starts", tone: "bad" });
  const acts = find(popover.blocks, "acts-d33");
  assert.deepEqual(acts?.type === "card" && acts.buttons, [
    { type: "button", id: "view-d33", label: "View", tap: { url } },
    { type: "button", id: "replace-d33", label: "Replace", action: "document-replace", values: { document: "d33" }, style: "primary" },
  ]);
  const version = find(popover.blocks, "version-d32");
  assert.deepEqual(version?.type === "card" && [version.subtitle, version.buttons], [
    "linked file · added 30 Nov 2022 · expired 1 Dec 2024",
    [{ type: "button", id: "view-d32", label: "View", tap: { url: "https://files.example/w2/height-2022.pdf" } }],
  ]);
});
