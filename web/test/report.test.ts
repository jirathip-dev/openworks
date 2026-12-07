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
const crew = ["Ana Silva", "Ben Okafor", "Lena Kovac", "Sam Ito"];
const empty: DailyReport = { jobs: [], job: null, day: "2026-12-01", condition: null, crew, people: [], photos: [], done: "", issues: "", safe: false, earlier: [] };
const filled: DailyReport = {
  jobs: ["Install, Bay 4", "Strip-out, Block A", "Inspection, Library"],
  job: "Install, Bay 4",
  day: "2026-12-01",
  condition: "rain",
  crew,
  people: [
    { id: "p1", person: "Ana Silva", hours: "8" },
    { id: "p2", person: "Ben Okafor", hours: "8" },
    { id: "p3", person: "Lena Kovac", hours: "6.5" },
  ],
  photos: [photo("f1", "north-wall.jpg", "North wall"), photo("f2", "frames.jpg", "Frames")],
  done: "Fixed the last two frames on the north wall.",
  issues: "Rain stopped work 10:00 to 11:30.",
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

test("a new day's report draws the approved empty design", async () => {
  assert.deepEqual(await drawn({ read: { reports: () => empty } }), fixture("empty"));
});

test("a written report with a pack's end-of-day fields draws the approved filled design", async () => {
  const want = fixture("filled");
  const pack = want.blocks.find((b: Block) => b.id === "pack-report");
  const got = await drawn({ shell: () => ({ org: "Northgate Works", waiting: 3 }), read: { reports: async () => filled }, slots: { "pack-report": [{ pack: "Example pack", blocks: pack.blocks }] } });
  assert.deepEqual(got, { ...want, blocks: want.blocks.map(unslotted) });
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
