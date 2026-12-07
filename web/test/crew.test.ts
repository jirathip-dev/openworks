import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, type Openworks } from "../src/index.ts";
import type { Crews } from "../src/screens/crew.ts";

const fixture = (state: string) => JSON.parse(readFileSync(new URL(`../../docs/design/default-screens/screens/crew.${state}.json`, import.meta.url), "utf8"));
const drawn = async (o: Openworks) => {
  const b: Block = await openworks(o).screen("/crew");
  if (b.type !== "screen") throw new Error(`crew drew a ${b.type}`);
  return b;
};

const filled: Crews = {
  teams: [
    { id: "ca", name: "Crew A", lead: "Ana Silva", people: 4, where: "Bay 4", out: true },
    { id: "cb", name: "Crew B", lead: "Tomás Reyes", people: 3, where: "Block A", out: true },
    { id: "cc", name: "Crew C", lead: "Mei Tanaka", people: 4, where: "Main hall", out: true },
    { id: "cd", name: "Crew D", lead: "Kwame Mensah", people: 2, where: "yard", out: false },
  ],
  things: [
    { tag: "L-2", name: "Lift L-2", kind: "Lift", where: "Bay 4", status: "on site", next: "2026-12-07" },
    { tag: "V-1", name: "Van V-1", kind: "Van", where: "Bay 4", status: "on site", next: "2026-12-07" },
    { tag: "G-3", name: "Generator G-3", kind: "Generator", where: "yard", status: "free", next: "2026-12-09" },
    { tag: "S-1", name: "Scaffold set S-1", kind: "Access", where: "Block A", status: "on site" },
    { tag: "L-1", name: "Lift L-1", kind: "Lift", where: "workshop", status: "out of service" },
  ],
  people: [
    { id: "u1", name: "Ana Silva", role: "Lead", team: "Crew A" },
    { id: "u2", name: "Tomás Reyes", role: "Lead", team: "Crew B" },
    { id: "u3", name: "Mei Tanaka", role: "Lead", team: "Crew C" },
    { id: "u4", name: "Kwame Mensah", role: "Lead", team: "Crew D" },
    { id: "u5", name: "Priya Nair", role: "Planner" },
  ],
};

test("with no crew data the Crew and equipment destination draws the approved empty screen", async () => {
  assert.deepEqual(await drawn({ shell: () => ({ org: null, waiting: 0 }) }), fixture("empty"));
});

test("a host's crews, equipment and people draw the approved filled screen, the pack's reminders in its slot", async () => {
  const want = fixture("filled");
  const slot = want.blocks.find((b: Block) => b.id === "people").blocks.find((b: Block) => b.id === "pack-crew");
  delete slot.footer;
  const got = await drawn({ shell: () => ({ org: "Northgate Works", waiting: 3 }), read: { crew: () => filled }, slots: { "pack-crew": [{ pack: "Example pack", blocks: slot.blocks }] } });
  assert.deepEqual(got, want);
});

test("with no pack installed the filled screen has no pack slot", async () => {
  const got = await drawn({ read: { crew: () => filled } });
  const people = got.blocks?.find((b) => b.id === "people");
  assert.deepEqual(people?.type === "section" && people.blocks?.map((b) => b.id), ["people-rows", "invite"]);
});
