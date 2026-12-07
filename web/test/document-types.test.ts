import assert from "node:assert/strict";
import { test } from "node:test";
import { check, start, view, type Action, type Answer, type Block } from "@jirathip-dev/blocks";
import { openworks, type Openworks } from "../src/index.ts";
import type { DocumentType } from "../src/documents.ts";
import type { Crews } from "../src/screens/crew.ts";

const type = (key: string, name: string, retired = false): DocumentType => ({ key, name, retired });
const types = [type("first_aid", "First aid"), type("height", "Working at height"), type("rigging", "Rigging"), type("hot_work", "Hot work permit", true)];
const crews = (write: boolean, list = types): Crews => ({ teams: [], things: [], people: [], documents: { write, types: list } });

const drawn = async (o: Openworks) => {
  const b: Block = await openworks(o).screen("/crew");
  if (b.type !== "screen") throw new Error(`crew drew a ${b.type}`);
  return b;
};

const find = (blocks: Block[] | null | undefined, id: string): Block | undefined => {
  for (const b of blocks ?? []) {
    if (b.id === id) return b;
    const inner = ("blocks" in b && find(b.blocks, id)) || ("rows" in b && find(b.rows, id)) || ("buttons" in b && find(b.buttons, id));
    if (inner) return inner;
  }
  return undefined;
};

const section = async (c: Crews) => {
  const screen = await drawn({ read: { crew: () => c } });
  const s = find(screen.blocks, "document-types");
  if (s?.type !== "section") throw new Error("no document types section");
  return { screen, s };
};

test("an Owner or documents-right holder sees each type with a handle, a rename card, Retired with Restore, and Add at the foot", async () => {
  const { screen, s } = await section(crews(true));
  assert.deepEqual(check(screen), []);
  assert.deepEqual(screen.state, { editing: null });
  assert.deepEqual(
    s.blocks.map((b) => b.id),
    ["types-note", "type-rows", "retired", "type-add"],
  );
  const rows = find(s.blocks, "type-rows");
  assert.deepEqual(rows?.type === "list" && [rows.rows.map((r) => r.id), rows.reorder], [
    ["type-first_aid", "type-first_aid-edit", "type-height", "type-height-edit", "type-rigging", "type-rigging-edit"],
    { action: "type-order", name: "order" },
  ]);
  const row = find(s.blocks, "type-rigging");
  assert.deepEqual(row?.type === "row" && [row.title, row.handle, row.tap], ["Rigging", true, { set: [{ key: "editing", to: "rigging" }] }]);
  const form = find(s.blocks, "type-rigging-form");
  assert.deepEqual(form?.type === "form" && [form.fields, form.submit], [
    [{ type: "text", name: "name_rigging", label: "Name", value: "Rigging" }],
    { label: "Save", action: "type-save", values: { key: "rigging" } },
  ]);
  assert.deepEqual(find(s.blocks, "retire-rigging"), { type: "button", id: "retire-rigging", label: "Retire", action: "type-retire", values: { key: "rigging" } });
  const retired = find(s.blocks, "retired");
  assert.deepEqual(retired?.type === "card" && [retired.fold, retired.blocks?.map((b) => b.type === "card" && [b.title, b.buttons])], [
    { line: "Retired (1)" },
    [["Hot work permit", [{ type: "button", id: "restore-hot_work", label: "Restore", action: "type-restore", values: { key: "hot_work" } }]]],
  ]);
  const add = find(s.blocks, "type-add");
  assert.deepEqual(add?.type === "form" && add.submit, { label: "Add", action: "type-save" });
});

test("tapping a type swaps its row for its name field in place, and Cancel swaps it back", async () => {
  const { screen, s } = await section(crews(true));
  const idle = view(screen, start(screen));
  assert.deepEqual(["type-rigging", "type-rigging-edit"].map((id) => idle.hidden.has(id)), [false, true]);
  const row = find(s.blocks, "type-rigging");
  const tapped = row?.type === "row" ? row.tap?.set?.[0] : undefined;
  const editing = view(screen, { ...start(screen), [tapped?.key ?? ""]: tapped?.to ?? null });
  assert.deepEqual(["type-rigging", "type-rigging-edit", "type-height", "type-height-edit"].map((id) => editing.hidden.has(id)), [true, false, false, true]);
  const cancel = find(s.blocks, "cancel-rigging");
  const back = cancel?.type === "button" ? cancel.tap?.set?.[0] : undefined;
  const cancelled = view(screen, { ...start(screen), editing: "rigging", [back?.key ?? ""]: back?.to ?? "" });
  assert.deepEqual(["type-rigging", "type-rigging-edit"].map((id) => cancelled.hidden.has(id)), [false, true]);
});

test("with no types yet the list says what they are for, and Add sits right under it", async () => {
  const { s } = await section(crews(true, []));
  const rows = find(s.blocks, "type-rows");
  assert.deepEqual(rows?.type === "list" && [rows.rows, rows.empty], [[], "No document types yet. Add the first below, say First aid or Working at height; then documents can be added to people and jobs can require them."]);
  assert.deepEqual(
    s.blocks.map((b) => b.id),
    ["types-note", "type-rows", "type-add"],
  );
});

test("someone without the documents right sees the list read only: no handles, taps, Add or Restore", async () => {
  const { screen, s } = await section(crews(false));
  assert.equal(screen.state, undefined);
  const note = find(s.blocks, "types-note");
  assert.equal(note?.type === "text" && note.markdown, "The papers a person can hold. Only an Owner or someone with the documents right can change this list.");
  const rows = find(s.blocks, "type-rows");
  assert.deepEqual(rows?.type === "list" && [rows.rows, rows.reorder], [
    [
      { type: "row", id: "type-first_aid", title: "First aid" },
      { type: "row", id: "type-height", title: "Working at height" },
      { type: "row", id: "type-rigging", title: "Rigging" },
    ],
    undefined,
  ]);
  assert.deepEqual([find(s.blocks, "type-add"), find(s.blocks, "restore-hot_work")], [undefined, undefined]);
});

test("Retire goes to the host at once and answers with an Undo that restores the type", async () => {
  const sent: Action[] = [];
  const o = (answer: Answer): Openworks => ({ read: { crew: () => crews(true) }, act: (a) => (sent.push(a), answer) });
  const retire = { action: "type-retire", screen: "crew", values: { key: "rigging" } };
  assert.deepEqual(await openworks(o({})).act(retire, "/crew"), {
    toast: { title: "Retired Rigging. It stays on documents already held.", undo: { label: "Undo", action: "type-restore", values: { key: "rigging" } } },
  });
  const refused = { toast: { title: "needs documents", tone: "bad" as const } };
  assert.deepEqual(await openworks(o(refused)).act(retire, "/crew"), refused);
  const save = { action: "type-save", screen: "crew", values: { name: "Scaffold card" } };
  assert.deepEqual(await openworks(o({ close: true })).act(save, "/crew"), { close: true });
  assert.deepEqual(sent, [retire, retire, save]);
});
