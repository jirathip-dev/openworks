import assert from "node:assert/strict";
import { test } from "node:test";
import type { Block } from "@jirathip-dev/blocks";
import { start } from "../src/camera.ts";
import { openworks, type Openworks } from "../src/index.ts";
import type { Photo } from "../src/photo.ts";
import type { DailyReport } from "../src/screens/reports.ts";

type Stream = { id: string };

const camera = (devices: { getUserMedia: () => Promise<Stream> } | null) => {
  const seen: string[] = [];
  const shown: Stream[] = [];
  const done = start(devices, {
    live: (s) => {
      shown.push(s);
      seen.push("live");
    },
    pick: () => seen.push("picker"),
  });
  return { done, seen, shown };
};

test("with the camera permission refused the phone's own picker opens instead of the live picture", async () => {
  const refused = camera({ getUserMedia: () => Promise.reject(new DOMException("Permission denied", "NotAllowedError")) });
  await refused.done;
  assert.deepEqual(refused.seen, ["picker"]);

  const none = camera(null);
  await none.done;
  assert.deepEqual(none.seen, ["picker"]);
});

test("with the camera granted the live picture shows and no picker opens", async () => {
  const stream = { id: "back" };
  const asked: MediaStreamConstraints[] = [];
  const granted = camera({
    getUserMedia: (c?: MediaStreamConstraints) => {
      asked.push(c ?? {});
      return Promise.resolve(stream);
    },
  });
  await granted.done;
  assert.deepEqual(granted.seen, ["live"]);
  assert.equal(granted.shown[0], stream);
  assert.deepEqual(asked, [{ video: { facingMode: "environment" }, audio: false }]);
});

const photo: Photo = {
  id: "f3",
  src: "data:image/svg+xml,c3",
  width: 1600,
  height: 1200,
  alt: "Column C3 with a crack beside valve V-12",
  name: "column-c3.jpg",
  back: { label: "Daily report", to: "/reports" },
  about: "**Install, Bay 4** · daily report **Tue 1 Dec 2026** · photo 3 of 5",
  marks: [
    { id: "b1", kind: "ellipse", at: [0.38, 0.25], to: [0.54, 0.74], author: "Ben Okafor", made: "2026-12-01T10:51", yours: false },
    { id: "b2", kind: "text", at: [0.06, 0.11], text: "crack ~40 mm wide", author: "Ben Okafor", made: "2026-12-01T10:52", yours: false },
    { id: "a1", kind: "arrow", at: [0.9, 0.62], to: [0.785, 0.42], author: "Ana Silva", made: "2026-12-01T14:05", yours: true },
    { id: "a2", kind: "text", at: [0.5, 0.8], text: "valve V-12 weeping", author: "Ana Silva", made: "2026-12-01T14:06", yours: true },
  ],
  signed: null,
  undo: true,
  saved: "text",
  saving: null,
  unsaved: 0,
  before: null,
  after: null,
};

const screen = async (o: Openworks, path: string) => {
  const b: Block = await openworks(o).screen(path);
  if (b.type !== "screen") throw new Error(`drew a ${b.type}`);
  return b.blocks ?? [];
};

const find = (blocks: Block[] | null | undefined, id: string): Block | undefined => {
  for (const b of blocks ?? []) {
    if (b.id === id) return b;
    const inner = ("blocks" in b && find(b.blocks, id)) || ("rows" in b && find(b.rows, id));
    if (inner) return inner;
  }
  return undefined;
};

const read = (p: Photo) => ({ photo: () => p });

test("a photo opens the shared markup screen: tools on the photo, every mark with its author, Undo and the saved toast's Undo", async () => {
  const blocks = await screen(read(photo), "/reports/photo/f3");
  assert.deepEqual(find(blocks, "back"), { type: "button", id: "back", label: "← Daily report", style: "plain", tap: { open: "/reports" } });
  const media = find(blocks, "photo-marks");
  assert.equal(media?.type, "media");
  if (media?.type !== "media") return;
  assert.deepEqual(media.tools, ["arrow", "ellipse", "text"]);
  assert.deepEqual([media.draw, media.move, media.remove].map((g) => g?.name), ["draw", "move", "remove"]);
  assert.equal(media.caption, "column-c3.jpg · 4 marks by 2 people · the photo itself is never changed");
  assert.deepEqual(media.marks, [
    { id: "b1", kind: "ellipse", at: [0.38, 0.25], to: [0.54, 0.74], tone: "info", fixed: true, group: "Ben Okafor" },
    { id: "b2", kind: "text", at: [0.06, 0.11], text: "crack ~40 mm wide (Ben)", tone: "info", fixed: true, group: "Ben Okafor" },
    { id: "a1", kind: "arrow", at: [0.9, 0.62], to: [0.785, 0.42], tone: "accent" },
    { id: "a2", kind: "text", at: [0.5, 0.8], text: "valve V-12 weeping (Ana)", tone: "accent" },
  ]);
  assert.deepEqual(find(blocks, "undo"), { type: "button", id: "undo", label: "↶ Undo my last mark", action: "undo-mark", style: "plain" });
  assert.deepEqual(find(blocks, "saved"), { type: "toast", id: "saved", title: "Note saved. Everyone who can see this photo sees it with your name.", tone: "ok", undo: { action: "undo-mark", label: "Undo" } });
  const rows = find(blocks, "mark-rows");
  assert.deepEqual(rows?.type === "list" && rows.rows?.map((r) => [r.title, r.subtitle]), [
    ["Circle · Ben Okafor", "Tue 1 Dec 10:51 · dashed, read only"],
    ["Note · Ben Okafor", "Tue 1 Dec 10:52 · dashed, read only"],
    ["Arrow · Ana Silva (you)", "Tue 1 Dec 14:05 · solid, yours to move or delete"],
    ["Note · Ana Silva (you)", "Tue 1 Dec 14:06 · solid, yours to move or delete"],
  ]);
  assert.equal(find(blocks, "take-after")?.type, "button");
});

test("with nothing marked Undo is grey; a save that failed stays with Retry now", async () => {
  const blocks = await screen(read({ ...photo, marks: [], undo: false, saved: null, unsaved: 1 }), "/reports/photo/f3");
  assert.equal(find(blocks, "undo")?.type === "button" && find(blocks, "undo")?.enabled, false);
  assert.equal(find(blocks, "hint")?.type, "text");
  assert.deepEqual(find(blocks, "unsaved"), { type: "toast", id: "unsaved", title: "Offline: 1 mark not saved yet. Kept on this phone.", tone: "bad", undo: { action: "retry-marks", label: "Retry now" } });
});

test("a signed inspection's photo has no tools, no Undo and every mark read only, its author's too", async () => {
  const blocks = await screen(read({ ...photo, signed: "Signed by Grace Lim on Thu 3 Dec." }), "/reports/photo/f3");
  const media = find(blocks, "photo-marks");
  assert.equal(media?.type === "media" && (media.tools ?? media.draw ?? media.move ?? media.remove), undefined);
  assert.equal(media?.type === "media" && media.marks?.every((m) => m.fixed), true);
  assert.equal(find(blocks, "undo"), undefined);
  assert.equal(find(blocks, "take-after"), undefined);
  assert.equal(find(blocks, "signed")?.type, "toast");
});

test("Take after photo opens the camera with the before over the live picture and the picker beside it", async () => {
  const o = read(photo);
  const answer = await openworks(o).act({ action: "take-after", screen: "photo" }, "/reports/photo/f3");
  assert.deepEqual(answer, { open: "/reports/photo/f3/after" });
  const blocks = await screen(o, "/reports/photo/f3/after");
  assert.deepEqual(find(blocks, "viewfinder"), { type: "camera", id: "viewfinder", before: photo.src, width: 1600, height: 1200, opacity: 40, action: "after-taken", values: { photo: "f3" }, pick: "after-pick" });
  assert.deepEqual(find(blocks, "after-pick"), { type: "form", id: "after-pick", action: "after-taken", fields: [{ type: "upload", name: "after", label: "Camera blocked? Pick a photo instead", capture: true, accept: ["image"] }] });
});

test("deleting your note asks first; an arrow goes to the host at once", async () => {
  const acts: string[] = [];
  const o: Openworks = { ...read(photo), act: (a) => (acts.push(String(a.values?.["mark"])), {}) };
  const note = await openworks(o).act({ action: "photo-mark", screen: "photo", values: { name: "remove", mark: "a2" } }, "/reports/photo/f3");
  assert.deepEqual(note, { open: "/reports/photo/f3?which=note-a2" });
  const asked = find(await screen(o, "/reports/photo/f3?which=note-a2"), "delete-note");
  assert.equal(asked?.type === "card" && asked.title, "Delete this note?");
  await openworks(o).act({ action: "photo-mark", screen: "photo", values: { name: "remove", mark: "a1" } }, "/reports/photo/f3");
  await openworks(o).act({ action: "photo-mark", screen: "photo", values: { name: "remove", mark: "a2", sure: true } }, "/reports/photo/f3");
  assert.deepEqual(acts, ["a1", "a2"]);
});

test("an after shows before and after side by side, each opening its own photo", async () => {
  const after = { id: "f9", src: "data:image/svg+xml,after", taken: "2026-12-02T09:18", by: "Ana Silva", marks: 2 };
  const blocks = await screen(read({ ...photo, after }), "/reports/photo/f3");
  const images = find(blocks, "pair-images");
  assert.deepEqual(images?.type === "images" && images.items.map((i) => [i.caption, i.src]), [["Before", photo.src], ["After", after.src]]);
  assert.deepEqual(find(blocks, "pair-after"), { type: "row", id: "pair-after", title: "After", subtitle: "Wed 2 Dec 09:18 · Ana Silva", badge: { text: "✎ 2", tone: "accent" }, tap: { open: "/reports/photo/f9" }, accessory: "chevron" });
  assert.equal(find(blocks, "take-after")?.type === "button" && find(blocks, "take-after")?.label, "📷 Retake after photo");
});

test("the daily report's photos show each one's mark count and open it", async () => {
  const report: DailyReport = { jobs: [], job: null, day: "2026-12-01", condition: null, crew: [], people: [], photos: [{ id: "f1", name: "north-wall.jpg", src: "x", marks: 0 }, { id: "f3", name: "column-c3.jpg", src: "y", marks: 4, after: true }], done: "", issues: "", safe: false, earlier: [] };
  const rows = find(await screen({ read: { reports: () => report } }, "/reports"), "report-photo-marks");
  assert.deepEqual(rows?.type === "list" && rows.rows, [
    { type: "row", id: "photo-f1", title: "Photo 1", subtitle: "north-wall.jpg", tap: { open: "/reports/photo/f1" }, accessory: "chevron" },
    { type: "row", id: "photo-f3", title: "Photo 2", subtitle: "column-c3.jpg · has after", badge: { text: "✎ 4", tone: "accent" }, tap: { open: "/reports/photo/f3" }, accessory: "chevron" },
  ]);
});
