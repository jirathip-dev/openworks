import assert from "node:assert/strict";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import type { Local } from "@jirathip-dev/blocks/shell";
import { openworks } from "../src/index.ts";
import type { OpenSeat, Requirements } from "../src/documents.ts";
import type { Job, Opened, Plan } from "../src/screens/planner.ts";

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

const sheets = (v: unknown): string[] => {
  if (Array.isArray(v)) return v.flatMap(sheets);
  return v && typeof v === "object" ? Object.entries(v).flatMap(([k, x]) => (k === "sheet" && typeof x === "string" ? [x] : sheets(x))) : [];
};

const boxes = async (app: Local, b: Block): Promise<Block[]> => (await Promise.all([...new Set(sheets(b))].map(async (s) => { const box = await app.screen(s); return [box, ...(await boxes(app, box))]; }))).flat();

const screen = async (p: Plan, path = "/planner/job/j1") => {
  const app = openworks({ shell: () => ({ org: "Northgate Works", waiting: 0 }), read: { planner: () => p } });
  const b: Block = await app.screen(path);
  return b.type === "screen" ? [...(b.blocks ?? []), ...(await boxes(app, b))] : [];
};

const drawn = (seats: Seat[]) => screen(plan(seats));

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
  assert.equal(find(blocks, "seats-note"), undefined);
  const rows = find(blocks, "seat-rows");
  assert.deepEqual(rows?.type === "list" && rows.rows, [
    { type: "row", id: "s1", title: "Ana Silva", subtitle: "Lead", badge: { text: "✓ valid", tone: "ok" }, tap: { sheet: "/planner/job/j1?box=documents-w1" }, accessory: "chevron" },
    { type: "row", id: "s2", title: "Ben Okafor", subtitle: "Rigger", badge: { text: "✕ not valid", tone: "bad" }, tap: { sheet: "/planner/job/j1?box=documents-w2" }, accessory: "chevron" },
  ]);
  assert.deepEqual(ids(modal(blocks, "documents-w1").blocks), ["required-head", "need-first_aid", "other-head", "other-d14"]);
  const popover = modal(blocks, "documents-w2");
  assert.deepEqual(ids(popover.blocks), ["required-head", "need-first_aid", "need-height", "need-rigging", "other-head", "other-d41", "other-d42"]);
  assert.deepEqual(find(popover.blocks, "other-head"), { type: "text", id: "other-head", markdown: "**Other documents (2)**" });
  assert.equal(popover.message, "Rigger on Install, Bay 4. Not valid: Working at height expires Fri 11 Dec, before the job starts; Rigging none held. Checked against the job's days, Mon 14 Dec to Fri 18 Dec, UTC+07:00.");
});

test("a required type shows View and Replace when held, Upload when missing, and its Earlier versions with who replaced it and when; other documents View only", async () => {
  const popover = modal(await drawn([ben]), "documents-w2");
  const card = (id: string) => find(popover.blocks, id);
  const height = card("need-height");
  assert.deepEqual(height?.type === "card" && [height.badge, height.subtitle], [{ text: "✕ not valid", tone: "bad" }, { text: "d33.pdf · added Mon 2 Dec 2024 · expires Fri 11 Dec, before the job starts", tone: "bad" }]);
  assert.deepEqual(labels(height), ["View document-view", "Replace document-replace", "View document-view", "View document-view"]);
  const earlier = card("earlier-d33");
  assert.deepEqual(earlier?.type === "card" && [earlier.fold, earlier.blocks?.map((v) => v.type === "card" && [v.title, v.subtitle])], [
    { line: "Earlier versions (2)" },
    [
      ["Replaced by Ana Silva, Mon 2 Dec 2024", "d32.pdf · added Wed 30 Nov 2022 · expired Sun 1 Dec 2024"],
      ["Replaced by Tomás Reyes, Wed 30 Nov 2022", "d31.pdf · added Wed 30 Nov 2022 · expired Sun 1 Dec 2024"],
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
  assert.deepEqual(rigging?.type === "card" && rigging.subtitle, { text: "None held. Someone with the documents right can upload it.", tone: "bad" });
});

test("a document that runs out during the job draws the amber chip and names its day", async () => {
  const blocks = await drawn([lena]);
  const row = find(blocks, "s3");
  assert.deepEqual(row?.type === "row" && row.badge, { text: "⚠ expires during job", tone: "warn" });
  assert.equal(modal(blocks, "documents-w3").message, "Labourer on Install, Bay 4. Expires during the job: First aid on Wed 16 Dec. Checked against the job's days, Mon 14 Dec to Fri 18 Dec, UTC+07:00.");
  const card = find(modal(blocks, "documents-w3").blocks, "need-first_aid");
  assert.deepEqual(card?.type === "card" && card.badge, { text: "⚠ expires during job", tone: "warn" });
});

test("the seats end with the Crew documents PDF button and a line naming each missing or expiring document", async () => {
  const blocks = await drawn([ana, ben, lena]);
  const seats = find(blocks, "seats");
  assert.deepEqual(seats?.type === "section" && ids(seats.blocks), ["seat-rows", "crew-documents-pdf", "crew-documents-note"]);
  assert.deepEqual(find(blocks, "crew-documents-pdf"), { type: "button", id: "crew-documents-pdf", label: "Crew documents PDF", action: "crew-documents-pdf", values: { job: "j1" } });
  assert.deepEqual(find(blocks, "crew-documents-note"), {
    type: "text",
    id: "crew-documents-note",
    text: "One file for the client: a cover, then each person's divider and documents. Ben Okafor: Working at height expires Fri 11 Dec, before the job starts; Rigging missing. Lena Kovac: First aid expires Wed 16 Dec, during the job. The PDF says so.",
  });
  const valid = find(await drawn([ana]), "crew-documents-note");
  assert.deepEqual(valid?.type === "text" && valid.text, "One file for the client: a cover, then each person's divider and documents.");
  assert.equal(find(await drawn([]), "crew-documents-pdf"), undefined);
});

test("while the PDF builds the button reads Building PDF…, and a failed build says why and offers the button again", async () => {
  const opened = async (pdf: NonNullable<Opened["documents"]>["pdf"]) => {
    const p = plan([ben]);
    const o = p.open;
    if (!o?.documents) throw new Error("no documents");
    const b: Block = await openworks({ read: { planner: () => ({ ...p, open: { ...o, documents: { ...o.documents, pdf } } }) } }).screen("/planner/job/j1");
    return b.type === "screen" ? (b.blocks ?? []) : [];
  };
  const building = await opened("building");
  assert.deepEqual(find(building, "crew-documents-pdf"), { type: "text", id: "crew-documents-pdf", text: "Building PDF…" });
  assert.deepEqual(labels(find(building, "seats")), []);
  const failed = await opened({ failed: "photo.heic is not an image or a PDF that can be read" });
  assert.deepEqual(find(failed, "crew-documents-failed"), { type: "text", id: "crew-documents-failed", text: "The PDF was not built: photo.heic is not an image or a PDF that can be read. Try again.", tone: "bad" });
  assert.deepEqual(labels(find(failed, "seats")), ["Crew documents PDF crew-documents-pdf"]);
});

test("a document's number shows masked to its last 4 characters with its issue date, in the card and its earlier versions", async () => {
  const numbered = { ...held("d33", "Working at height", "before", "2026-12-11", [{ ...old("d32", "Ana Silva", "2024-12-02"), number: "WAH-20221130", issued: "2022-11-28" }]), number: "WAH-20241202", issued: "2024-11-29" };
  const short = { ...held("d41", "Forklift licence", "valid", "2030-06-02"), number: "F12" };
  const popover = modal(await drawn([{ ...ben, needed: [{ key: "height", type: "Working at height", held: numbered }], other: [short] }]), "documents-w2");
  const subtitle = (id: string) => {
    const b = find(popover.blocks, id);
    return b?.type === "card" ? b.subtitle : undefined;
  };
  assert.deepEqual(subtitle("need-height"), { text: "d33.pdf · No. ••••1202 · issued Fri 29 Nov 2024 · added Mon 2 Dec 2024 · expires Fri 11 Dec, before the job starts", tone: "bad" });
  assert.equal(subtitle("version-d32"), "d32.pdf · No. ••••1130 · issued Mon 28 Nov 2022 · added Wed 30 Nov 2022 · expired Sun 1 Dec 2024");
  assert.equal(subtitle("other-d41"), "d41.pdf · No. •••• · added Mon 2 Dec 2024 · expires Sun 2 Jun 2030");
  assert.ok(!JSON.stringify(popover).includes("WAH-"));
});

test("a linked file shows as linked file and its View opens the link, in the card and its earlier versions; Replace uploads over it", async () => {
  const url = "https://files.example/w2/height.pdf";
  const linked = { ...held("d33", "Working at height", "before", "2026-12-11", [{ ...old("d32", "Ana Silva", "2024-12-02"), link: "https://files.example/w2/height-2022.pdf" }]), link: url };
  const popover = modal(await drawn([{ ...ben, needed: [{ key: "height", type: "Working at height", held: linked }], other: [] }]), "documents-w2");
  const card = find(popover.blocks, "need-height");
  assert.deepEqual(card?.type === "card" && card.subtitle, { text: "linked file · added Mon 2 Dec 2024 · expires Fri 11 Dec, before the job starts", tone: "bad" });
  const acts = find(popover.blocks, "acts-d33");
  assert.deepEqual(acts?.type === "card" && acts.buttons, [
    { type: "button", id: "view-d33", label: "View", tap: { url } },
    { type: "button", id: "replace-d33", label: "Replace", action: "document-replace", values: { document: "d33" }, style: "primary" },
  ]);
  const version = find(popover.blocks, "version-d32");
  assert.deepEqual(version?.type === "card" && [version.subtitle, version.buttons], [
    "linked file · added Wed 30 Nov 2022 · expired Sun 1 Dec 2024",
    [{ type: "button", id: "view-d32", label: "View", tap: { url: "https://files.example/w2/height-2022.pdf" } }],
  ]);
});

type Candidate = OpenSeat["candidates"][number];

const person = (worker: string, name: string, chip: Candidate["chip"], reasons: Candidate["reasons"] = [], more: Partial<Candidate> = {}): Candidate => ({ worker, name, crew: "Crew A", chip, reasons, ...more });

const people: Candidate[] = [
  person("w8", "Ji-woo Han", "not_valid", [{ type: "First aid", standing: "expired", expires: "2026-11-02" }], { crew: null }),
  person("w7", "Tomás Reyes", "expiring", [{ type: "Working at height", standing: "during", expires: "2026-12-16" }], { crew: "Crew C", booked: { title: "Inspection, Library", start: "2026-12-15", end: "2026-12-17" } }),
  person("w6", "Priya Nair", "valid", [], { crew: "Crew B", booked: { title: "Roof sheeting", start: "2026-12-16", end: "2026-12-22" } }),
  person("w5", "Marco Bianchi", "valid", [], { crew: "Crew B" }),
  person("w2", "Ben Okafor", "not_valid", [
    { type: "Working at height", standing: "before", expires: "2026-12-11" },
    { type: "Rigging", standing: "missing" },
  ]),
];

const rigger = (candidates: Candidate[]): OpenSeat => ({ seat: "s3", title: "Rigger", needs: ["First aid", "Working at height", "Rigging"], candidates });

const picker = (blocks: Block[]) => {
  const m = find(blocks, "assign-s3");
  if (m?.type !== "modal") throw new Error("no picker");
  return m;
};

test("each picker row shows the icon and tone of the chip their seat shows once they are seated", async () => {
  const blocks = await screen(plan([rigger(people)]));
  for (const p of people) {
    const r = find(picker(blocks).blocks, p.worker);
    const seated = await screen(plan([{ seat: "s3", title: "Rigger", worker: p.worker, name: p.name, chip: p.chip, needed: [], other: [], write: false }]));
    const row = find(seated, "s3");
    const docs = r && "cells" in r ? r.cells["docs"] : undefined;
    assert.ok(row?.type === "row" && row.badge && typeof docs === "object" && docs !== null && "tone" in docs, p.name);
    assert.equal(docs.tone, row.badge.tone, p.name);
    assert.ok(row.badge.text.startsWith(`${docs.text} `), p.name);
  }
});

test("the picker is a checklist grouped by crew, one line a person, with no intro", async () => {
  const blocks = await screen(plan([rigger(people)]));
  const m = picker(blocks);
  assert.equal(m.title, "Seat a Rigger · Install, Bay 4");
  assert.equal(m.message, undefined);
  assert.equal(m.cancel, "Close");
  assert.deepEqual(find(m.blocks, "find"), { type: "form", id: "find", fields: [{ type: "search", name: "who", label: "Search", placeholder: "Name or crew", filters: "candidates-s3" }] });
  const t = find(m.blocks, "candidates-s3");
  assert.ok(t?.type === "table");
  assert.deepEqual(t.select, { actions: [{ action: "seat-people", label: "Seat" }] });
  assert.deepEqual(
    t.rows.map((r) => (r.group ? `${String(r.cells["name"])}:` : r.id)),
    ["Crew A:", "w2", "Crew B:", "w5", "w6", "Crew C:", "w7", "No crew:", "w8"],
  );
  assert.deepEqual(find(m.blocks, "w5"), { id: "w5", cells: { name: "Marco Bianchi", docs: { text: "✓", tone: "ok" } } });
  assert.deepEqual(find(m.blocks, "w6"), { id: "w6", cells: { name: "Priya Nair", docs: { text: "✓", tone: "ok" }, booked: { text: "booked", tone: "mute" } }, tap: { sheet: "/planner/job/j1?box=why-s3-w6" } });
  assert.deepEqual(find(m.blocks, "w2"), { id: "w2", cells: { name: "Ben Okafor", docs: { text: "✕", tone: "bad" } }, tap: { sheet: "/planner/job/j1?box=why-s3-w2" } });
});

test("a ⚠, ✕ or booked row's reasons open on tap as short chips", async () => {
  const blocks = await screen(plan([rigger(people)]));
  const reasons = (worker: string) => {
    const m = find(blocks, `why-s3-${worker}`);
    const l = m?.type === "modal" ? find(m.blocks, `why-rows-s3-${worker}`) : undefined;
    return l?.type === "list" ? l.rows.map((r) => (r.type === "row" ? [r.title, r.subtitle ?? r.value ?? "", r.badge?.text] : [])) : undefined;
  };
  assert.deepEqual(reasons("w2"), [
    ["Rigging", "", "✕ Missing"],
    ["Working at height", "Fri 11 Dec", "✕ Before job"],
  ]);
  assert.deepEqual(reasons("w7"), [
    ["Working at height", "Wed 16 Dec", "⚠ During job"],
    ["Inspection, Library", "Tue 15 Dec to Thu 17 Dec", "Booked"],
  ]);
  assert.deepEqual(reasons("w8"), [["First aid", "Mon 2 Nov", "✕ Expired"]]);
  assert.deepEqual(reasons("w6"), [["Roof sheeting", "Wed 16 Dec to Tue 22 Dec", "Booked"]]);
  assert.equal(find(blocks, "why-s3-w5"), undefined);
});

test("an open seat sits among the seats and opens its picker; with no one left the picker says so in one line", async () => {
  const blocks = await screen(plan([{ seat: "s1", title: "Lead", worker: "w1", name: "Ana Silva", chip: "valid", needed: [], other: [], write: false }, rigger([])]));
  const rows = find(blocks, "seat-rows");
  assert.deepEqual(rows?.type === "list" && rows.rows.map((r) => r.id), ["s1", "s3"]);
  assert.deepEqual(find(blocks, "s3"), { type: "row", id: "s3", title: "Open seat", subtitle: "Rigger", value: "Assign", tap: { sheet: "/planner/job/j1?box=assign-s3" }, accessory: "chevron" });
  assert.equal(find(blocks, "seats-note"), undefined);
  const m = picker(blocks);
  assert.deepEqual(m.blocks, [{ type: "text", id: "no-one", markdown: "No one left to seat." }]);
  assert.deepEqual([m.message, m.cancel], [undefined, "Close"]);
});

test("open seats with one title share one picker, and its ticks seat each person in the next open seat through the host", async () => {
  const two = plan([rigger(people), { ...rigger(people), seat: "s5" }]);
  const blocks = await screen(two);
  assert.deepEqual([find(blocks, "s3"), find(blocks, "s5")].map((r) => r?.type === "row" && r.tap), [{ sheet: "/planner/job/j1?box=assign-s3" }, { sheet: "/planner/job/j1?box=assign-s3" }]);
  assert.equal(find(blocks, "assign-s5"), undefined);
  const seen: unknown[] = [];
  const o = openworks({ read: { planner: () => two }, act: (a) => (seen.push([a.action, a.values]), { close: true }) });
  const tick = (rows: string[]) => Promise.resolve(o.act({ action: "seat-people", block: "candidates-s3", screen: "planner", values: { rows } }, "/planner/job/j1"));
  assert.deepEqual(await tick(["w5", "w7"]), { close: true });
  assert.deepEqual(seen, [
    ["seat-person", { seat: "s3", worker: "w5" }],
    ["seat-person", { seat: "s5", worker: "w7" }],
  ]);
  seen.length = 0;
  assert.deepEqual(await tick(["w5", "w7", "w2"]), { toast: { title: "2 open seats", tone: "bad" } });
  assert.deepEqual(seen, []);
});

const counted = (id: string, start: string, end: string, documents?: Requirements): Job => ({ ...job, id, title: `Job ${id}`, start, end, documents });

const jobs: Job[] = [
  counted("a", "2026-12-14", "2026-12-18", { seated: 3, notValid: 0, expiring: 1 }),
  counted("b", "2026-12-07", "2026-12-10", { seated: 4, notValid: 2, expiring: 0 }),
  counted("c", "2026-12-15", "2026-12-17", { seated: 5, notValid: 2, expiring: 2 }),
  counted("d", "2026-12-16", "2026-12-22", { seated: 3, notValid: 0, expiring: 2 }),
  counted("e", "2026-12-08", "2026-12-10", { seated: 3, notValid: 0, expiring: 0 }),
  counted("f", "2026-12-16", "2026-12-17", { seated: 0, notValid: 0, expiring: 0 }),
];
const listed: Plan = { from: "2026-12-01", to: "2026-12-31", off: [], crews: [], sites: [], jobs };

test("a job row's documents chip counts its seats not valid and expiring during the job, in the table and the month's day list", async () => {
  const table = find(await screen(listed, "/planner/table"), "jobs");
  assert.ok(table?.type === "table");
  assert.deepEqual(table.columns.map((c) => c.id), ["job", "project", "site", "crew", "days", "status", "documents", "done"]);
  assert.deepEqual(
    table.rows.map((r) => [r.id, r.cells["days"], r.cells["documents"]]),
    [
      ["b", "Mon 7 Dec to Thu 10 Dec", { text: "✕ 2 not valid", tone: "bad" }],
      ["e", "Tue 8 Dec to Thu 10 Dec", { text: "✓ all valid", tone: "ok" }],
      ["a", "Mon 14 Dec to Fri 18 Dec", { text: "⚠ 1 expires during job", tone: "warn" }],
      ["c", "Tue 15 Dec to Thu 17 Dec", { text: "✕ 2 not valid, 2 expire during job", tone: "bad" }],
      ["d", "Wed 16 Dec to Tue 22 Dec", { text: "⚠ 2 expire during job", tone: "warn" }],
      ["f", "Wed 16 Dec to Thu 17 Dec", { text: "no one seated", tone: "mute" }],
    ],
  );
  const day = find(await screen(listed, "/planner/month/2026-12-16"), "day-rows");
  assert.ok(day?.type === "list");
  assert.deepEqual(
    day.rows.map((r) => r.type === "row" && [r.title, r.subtitle, r.badge]),
    [
      ["Job a", "Unassigned · ⚠ 1 seat expires during job", { text: "⚠ expires during job", tone: "warn" }],
      ["Job c", "Unassigned · ⚠ 2 seats expire during job", { text: "✕ 2 not valid", tone: "bad" }],
      ["Job d", "Unassigned · ⚠ 2 seats expire during job", { text: "⚠ expires during job", tone: "warn" }],
      ["Job f", "Unassigned", { text: "no one seated", tone: "mute" }],
    ],
  );
});
