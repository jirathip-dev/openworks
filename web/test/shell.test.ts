import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, theme, type Openworks } from "../src/index.ts";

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
