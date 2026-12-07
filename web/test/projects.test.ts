import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { openworks, type Openworks } from "../src/index.ts";
import type { Projects } from "../src/screens/projects.ts";

const fixture = (state: string) => JSON.parse(readFileSync(new URL(`../../docs/design/default-screens/screens/projects.${state}.json`, import.meta.url), "utf8"));
const drawn = async (path: string, o: Openworks) => {
  const b: Block = await openworks(o).screen(path);
  if (b.type !== "screen") throw new Error(`${path} drew a ${b.type}`);
  return { ...b, blocks: b.blocks ?? [] };
};

const filled: Projects = {
  which: "active",
  projects: [
    { id: "p1", name: "Harbour depot refit", client: "Port Authority", sites: 3, open: 7, status: { text: "on track", tone: "ok" }, start: "2026-10-05", end: "2027-02-26" },
    { id: "p2", name: "Elm Street housing", client: "Elm Street Trust", sites: 2, open: 5, status: { text: "behind", tone: "warn" }, start: "2026-09-14", end: "2027-04-30" },
    { id: "p3", name: "Civic library upgrade", client: "Town council", sites: 1, open: 3, status: { text: "on track", tone: "ok" }, start: "2026-11-02", end: "2027-01-29" },
    { id: "p4", name: "Riverside clinic", client: "Riverside Health", sites: 1, open: 2, status: { text: "handover", tone: "info" }, start: "2026-06-01", end: "2026-12-18" },
    { id: "p5", name: "Station car park", client: "Transit board", sites: 2, open: 0, status: { text: "planned", tone: "mute" }, start: "2027-01-11", end: "2027-03-19" },
  ],
  picked: {
    id: "p1",
    done: 64,
    sites: [
      { id: "s1", name: "Bay 4", address: "2 Harbour Road", jobs: 3 },
      { id: "s2", name: "Bay 6", address: "2 Harbour Road", jobs: 2 },
      { id: "s3", name: "Gatehouse", address: "1 Harbour Road", jobs: 2 },
    ],
  },
};

const shell = { org: "Northgate Works", waiting: 3 };
const packSite = () => {
  const want = fixture("filled").blocks.find((b: Block) => b.id === "sites").blocks.find((b: Block) => b.id === "pack-site");
  const { footer: _, ...section } = want;
  return { section, slots: { "pack-site": [{ pack: "Example pack", blocks: want.blocks }] } };
};

test("with no projects the screen is the approved empty design", async () => {
  const want = fixture("empty");
  assert.deepEqual(await drawn("/projects", { shell: () => ({ org: null, waiting: 0 }) }), want);
});

test("a picked project's line opens its sites, figures and pack fields as in the approved filled design", async () => {
  const want = fixture("filled");
  const { section, slots } = packSite();
  want.blocks.find((b: Block) => b.id === "sites").blocks.splice(-1, 1, section);
  const asked: (string | null)[] = [];
  const read: Openworks["read"] = { projects: ({ picked }) => (asked.push(picked), filled) };
  const tapped = want.blocks.find((b: Block) => b.id === "projects").rows[0].tap.open;
  assert.deepEqual(await drawn(tapped, { shell: () => shell, slots, read }), want);
  assert.deepEqual(asked, ["p1"]);
});

test("with no pack the picked project's sites have no pack section", async () => {
  const got = await drawn("/projects/p1", { read: { projects: () => filled } });
  const sites = got.blocks.find((b) => b.id === "sites");
  assert.deepEqual(sites?.type === "section" && sites.blocks?.map((b) => b.id), ["p1-figures", "site-rows", "new-site"]);
});

test("with no project picked the side panel asks for one", async () => {
  const { picked: _, ...open } = filled;
  const got = await drawn("/projects", { read: { projects: () => open }, slots: packSite().slots });
  assert.deepEqual(got.blocks.at(-1), fixture("empty").blocks.at(-1));
});
