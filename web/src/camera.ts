import { el, h, render, type AppBlocks } from "@jirathip-dev/blocks/shell";

type Renderer = AppBlocks[string];

type Ctx = Parameters<Renderer>[1];

type Camera = { id: string; before: string; width: number; height: number; opacity: number; action: string; values: Record<string, string>; pick: string };

type Devices<S> = { getUserMedia: (c: MediaStreamConstraints) => Promise<S> } | null;

/// Asks for the back camera: granted, the view shows the live picture; refused or missing, it opens the phone's own picker instead.
export const start = async <S>(devices: Devices<S>, view: { live: (stream: S) => void; pick: () => void }): Promise<void> => {
  const stream = await devices?.getUserMedia({ video: { facingMode: "environment" }, audio: false }).catch(() => null);
  if (stream) view.live(stream);
  else view.pick();
};

const said = (v: unknown) => (typeof v === "string" ? v : "");

const counted = (v: unknown, or: number) => (typeof v === "number" ? v : or);

const read = (b: Parameters<Renderer>[0]): Camera => ({
  id: said(b["id"]),
  before: said(b["before"]),
  width: counted(b["width"], 4),
  height: counted(b["height"], 3),
  opacity: counted(b["opacity"], 40),
  action: said(b["action"]),
  values: Object.fromEntries(Object.entries(typeof b["values"] === "object" && b["values"] !== null ? b["values"] : {}).map(([k, v]) => [k, said(v)])),
  pick: said(b["pick"]),
});

const quoted = (s: string) => s.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");

const ghost = (x: Camera) =>
  el("div", "mkv", `<svg viewBox="0 0 ${x.width} ${x.height}" preserveAspectRatio="xMidYMid slice" width="100%" height="100%" aria-hidden="true"><image href="${quoted(x.before)}" width="${x.width}" height="${x.height}" opacity="${x.opacity / 100}"/></svg>`);

const shown = (c: Ctx, block: Parameters<typeof render>[0]) => render(block, c) ?? h("div", "");

const shoot = async (video: HTMLVideoElement, x: Camera, c: Ctx) => {
  const canvas = h("canvas", "");
  canvas.width = video.videoWidth;
  canvas.height = video.videoHeight;
  canvas.getContext("2d")?.drawImage(video, 0, 0);
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/jpeg", 0.9));
  if (!blob || !c.file) return;
  const about = { screen: c.screen, block: x.id, field: "after", name: "after.jpg", mime: "image/jpeg", size: blob.size, progress: () => {}, signal: new AbortController().signal };
  const ref = await c.file(blob, about);
  await c.act({ action: x.action, block: x.id, values: { ...x.values, after: [ref.id] } });
};

/// The stand-in for blocks#765: Blocks' media frame holding the live back camera with the before over it, the opacity slider inside the view and a shutter.
export const camera: Renderer = (b, c) => {
  const x = read(b);
  const video = Object.assign(h("video", ""), { muted: true, playsInline: true, autoplay: true });
  video.setAttribute("aria-label", "Live camera picture with the before photo over it");
  const over = ghost(x);
  const slider = shown(c, { type: "form", id: `${x.id}-opacity`, fields: [{ type: "slider", name: "opacity", label: "Before photo shows at", min: 0, max: 100, step: 5, value: x.opacity, unit: "%" }] });
  slider.addEventListener("input", (e) => {
    if (e.target instanceof HTMLInputElement) over.querySelector("image")?.setAttribute("opacity", String(Number(e.target.value) / 100));
  });
  const shutter = shown(c, { type: "button", id: `${x.id}-shutter`, label: "◉ Take the after photo", style: "primary" });
  shutter.addEventListener("click", () => void shoot(video, x, c));
  const frame = h("figure", "media", h("div", "mkw", h("div", "mkz", video, over, h("div", "mko", slider))), shutter);
  let stream: MediaStream | undefined;
  const stop = () => stream?.getTracks().forEach((t) => t.stop());
  new MutationObserver((_, seen) => {
    if (frame.isConnected) return;
    stop();
    seen.disconnect();
  }).observe(document.body, { childList: true, subtree: true });
  void start(navigator.mediaDevices ?? null, {
    live: (s) => {
      stream = s;
      video.srcObject = s;
    },
    pick: () => {
      frame.replaceChildren(shown(c, { type: "text", id: `${x.id}-blocked`, markdown: "The camera is blocked or missing: pick a photo instead." }));
      requestAnimationFrame(() => document.querySelector<HTMLButtonElement>(`[data-id="${x.pick}"] .fuc`)?.click());
    },
  });
  return frame;
};
