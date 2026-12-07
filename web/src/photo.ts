import type { Action, Answer, Block, Mark as Drawn, Tone } from "@jirathip-dev/blocks";
import type { At } from "./screen.ts";
import type { Page } from "./shell.ts";

type Kind = "arrow" | "ellipse" | "text";

type Mark = { id: string; kind: Kind; at: [number, number]; to?: [number, number]; text?: string; author: string; made: string; yours: boolean };

type Shot = { id: string; src: string; taken: string; by: string; marks: number };

/// One photo to mark: its picture, where it came from, its marks with their authors, the save state, and its before or after.
export type Photo = {
  id: string;
  src: string;
  width: number;
  height: number;
  alt: string;
  name: string;
  back: { label: string; to: string };
  about: string;
  marks: Mark[];
  signed: string | null;
  undo: boolean;
  saved: Kind | null;
  saving: Kind | null;
  unsaved: number;
  before: Shot | null;
  after: Shot | null;
};

const words: Record<Kind, string> = { arrow: "Arrow", ellipse: "Circle", text: "Note" };

const tones: Tone[] = ["info", "ok", "warn"];

const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

const when = (iso: string) => {
  const d = new Date(`${iso.slice(0, 16)}Z`);
  return `${weekdays[d.getUTCDay()]} ${d.getUTCDate()} ${months[d.getUTCMonth()]} ${iso.slice(11, 16)}`;
};

const first = (name: string) => name.split(/[ @]/)[0] ?? name;

const colours = (marks: Mark[]) => {
  const others = [...new Set(marks.filter((m) => !m.yours).map((m) => m.author))];
  return (m: Mark): Tone => (m.yours ? "accent" : (tones[others.indexOf(m.author) % tones.length] ?? "info"));
};

const drawn = (p: Photo, tone: (m: Mark) => Tone) => (m: Mark): Drawn => ({
  id: m.id,
  kind: m.kind,
  at: m.at,
  ...(m.to ? { to: m.to } : {}),
  ...(m.kind === "text" ? { text: `${m.text ?? ""} (${first(m.author)})` } : {}),
  tone: tone(m),
  ...(m.yours && !p.signed ? {} : { fixed: true, group: m.author }),
});

const gesture = (name: string) => ({ action: "photo-mark", name });

const tools: Kind[] = ["arrow", "ellipse", "text"];

const editing = { tools, draw: gesture("draw"), move: gesture("move"), stretch: gesture("move"), remove: gesture("remove") };

const plural = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

const caption = (p: Photo) => {
  if (!p.marks.length) return `${p.name} · no marks yet`;
  const people = new Set(p.marks.map((m) => m.author)).size;
  return `${p.name} · ${plural(p.marks.length, "mark")} by ${people === 1 ? "1 person" : `${people} people`} · the photo itself is never changed`;
};

const media = (p: Photo): Block => ({
  type: "media",
  id: "photo-marks",
  src: p.src,
  alt: p.alt,
  width: p.width,
  height: p.height,
  caption: caption(p),
  marks: p.marks.map(drawn(p, colours(p.marks))),
  ...(p.signed ? {} : editing),
});

const state = (p: Photo): Block[] => {
  if (p.signed) return [{ type: "toast", id: "signed", title: `${p.signed} Marks are read only: no tools, nothing to add or delete.`, tone: "mute" }];
  if (p.unsaved) return [{ type: "toast", id: "unsaved", title: `Offline: ${plural(p.unsaved, "mark")} not saved yet. Kept on this phone.`, tone: "bad", undo: { action: "retry-marks", label: "Retry now" } }];
  if (p.saving) return [{ type: "toast", id: "saving", title: `Saving ${words[p.saving].toLowerCase()}…`, tone: "working" }];
  if (p.saved) return [{ type: "toast", id: "saved", title: `${words[p.saved]} saved. Everyone who can see this photo sees it with your name.`, tone: "ok", undo: { action: "undo-mark", label: "Undo" } }];
  return [];
};

const edits = (p: Photo): Block[] => {
  if (p.signed) return [];
  const hint: Block[] = p.marks.length ? [] : [{ type: "text", id: "hint", markdown: "Pick Arrow, Circle or Note, then drag on the photo." }];
  return [...hint, { type: "button", id: "undo", label: "↶ Undo my last mark", action: "undo-mark", style: "plain", ...(p.undo ? {} : { enabled: false }) }];
};

const row = (p: Photo, tone: (m: Mark) => Tone) => (m: Mark): Block => ({
  type: "row",
  id: `m-${m.id}`,
  title: `${words[m.kind]} · ${m.yours ? `${m.author} (you)` : m.author}`,
  subtitle: `${when(m.made)} · ${m.yours && !p.signed ? "solid, yours to move or delete" : "dashed, read only"}`,
  badge: { text: first(m.author), tone: tone(m) },
});

const list = (p: Photo): Block => ({
  type: "section",
  id: "marks",
  header: `Marks on this photo (${p.marks.length})`,
  footer: p.signed ? "On a signed inspection every mark is read only, your own too." : "Each mark saves the moment you draw it: there is no Done and nothing to lose by going back.",
  side: true,
  blocks: [{ type: "list", id: "mark-rows", rows: p.marks.map(row(p, colours(p.marks))) }],
});

const base = (at: At) => `/${at.at}/photo/${at.rest[1] ?? ""}`;

const shot = (at: At, label: string, s: Shot): Block => ({
  type: "row",
  id: `pair-${label.toLowerCase()}`,
  title: label,
  subtitle: `${when(s.taken)} · ${s.by}`,
  ...(s.marks ? { badge: { text: `✎ ${s.marks}`, tone: "accent" as const } } : {}),
  tap: { open: `/${at.at}/photo/${s.id}` },
  accessory: "chevron",
});

const pair = (p: Photo, at: At): Block => {
  const here: Shot = { id: p.id, src: p.src, taken: "", by: "", marks: p.marks.length };
  const [before, after] = p.before ? [p.before, here] : [here, p.after];
  const take: Block[] = p.signed || p.before ? [] : [{ type: "button", id: "take-after", label: p.after ? "📷 Retake after photo" : "📷 Take after photo", action: "take-after", style: p.after ? "plain" : "primary" }];
  const pictures: Block[] = after
    ? [
        { type: "images", id: "pair-images", items: [before, after].map((s, i) => ({ src: s.src, alt: i ? "After" : "Before", caption: i ? "After" : "Before" })) },
        { type: "list", id: "pair-rows", rows: [p.before ? shot(at, "Before", p.before) : null, p.after ? shot(at, "After", p.after) : null].filter((r): r is Block => r !== null) },
      ]
    : [];
  return {
    type: "section",
    id: "pair",
    header: "Before and after",
    footer: after ? "Side by side, each with its own marks. Tap one to open it." : "No after photo yet. The camera shows this photo faintly over the live picture so you can line them up.",
    side: true,
    blocks: [...pictures, ...take],
  };
};

const confirm = (p: Photo, at: At): Block[] => {
  const note = at.which?.startsWith("note-") ? p.marks.find((m) => `note-${m.id}` === at.which && m.yours) : undefined;
  if (!note || p.signed) return [];
  return [
    {
      type: "card",
      id: "delete-note",
      title: "Delete this note?",
      subtitle: `“${note.text ?? ""}” goes for everyone who sees this photo.`,
      tone: "bad",
      buttons: [
        { type: "button", id: "delete-note-yes", label: "Delete note", action: "photo-mark", values: { name: "remove", mark: note.id, sure: true }, style: "destructive" },
        { type: "button", id: "delete-note-no", label: "Keep it", tap: { open: base(at) }, style: "plain" },
      ],
    },
  ];
};

const marked = (p: Photo, at: At): Page => ({
  id: "photo",
  title: p.name,
  blocks: [
    { type: "button", id: "back", label: `← ${p.back.label}`, style: "plain", tap: { open: p.back.to } },
    { type: "text", id: "context", markdown: p.about },
    ...confirm(p, at),
    media(p),
    ...edits(p),
    ...state(p),
    list(p),
    pair(p, at),
  ],
});

const camera = (p: Photo, at: At): Page => ({
  id: "after-camera",
  title: "After photo",
  blocks: [
    { type: "button", id: "back", label: `← ${p.name}`, style: "plain", tap: { open: base(at) } },
    { type: "camera", id: "viewfinder", before: p.src, width: p.width, height: p.height, opacity: 40, action: "after-taken", values: { photo: p.id }, pick: "after-pick" },
    { type: "form", id: "after-pick", action: "after-taken", fields: [{ type: "upload", name: "after", label: "Camera blocked? Pick a photo instead", capture: true, accept: ["image"] }] },
  ],
});

const removing = (a: Action, p: Photo | null) => {
  const values = a.values ?? {};
  const asked = a.action === "photo-mark" && values["name"] === "remove" && !values["sure"];
  return asked ? p?.marks.find((m) => m.kind === "text" && m.yours && m.id === values["mark"]) : null;
};

const photoAt = (at: At) => {
  if (at.rest[0] !== "photo" || !at.rest[1]) return null;
  return at.rest[2] === "after" ? "camera" : "marked";
};

/// The host's reader of the photo a path names: `/<destination>/photo/<id>`, or its after camera with `/after` after it.
export type Photographed = (at: At) => Photo | null | Promise<Photo | null>;

/// The shared photo screen, or its after camera, at a photo's path; null on any other path.
export const photoPage = async (read: Photographed | undefined, at: At): Promise<Page | null> => {
  const shown = photoAt(at);
  if (!shown) return null;
  const p = (await read?.(at)) ?? null;
  if (!p) return { blocks: [] };
  return shown === "camera" ? camera(p, at) : marked(p, at);
};

const answered = (a: Action, at: At, p: Photo | null): Answer | undefined => {
  if (a.action === "take-after") return { open: `${base(at)}/after` };
  const note = removing(a, p);
  return note ? { open: `${base(at)}?which=note-${note.id}` } : undefined;
};

/// The photo screens' own answers, undefined for the host's, null off a photo's path: Take after photo opens the camera, and deleting a note asks first.
export const photoAnswer = async (read: Photographed | undefined, a: Action, at: At): Promise<Answer | undefined | null> => (photoAt(at) ? answered(a, at, (await read?.(at)) ?? null) : null);
