import type { Block, Tone } from "@jirathip-dev/blocks";

type Day = string;

type Standing = "valid" | "during" | "before" | "expired";

type Numbered = { number?: string; issued?: Day; link?: string };

type Version = Numbered & { id: string; file: string; added: Day; expires?: Day; replacedBy: string; replacedAt: Day };

type Held = Numbered & { id: string; type: string; file: string; standing: Standing; added: Day; expires?: Day; earlier: Version[] };

type Needed = { key: string; type: string; held: Held | null };

type Chip = "valid" | "expiring" | "not_valid";

type Checked = { job: string; start: Day; end: Day; zone: string };

export type SeatDocuments = { seat: string; title: string; worker: string; name: string; chip: Chip; needed: Needed[]; other: Held[]; write: boolean };

const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const parts = (d: Day) => {
  const [y = 0, m = 1, n = 1] = d.split("-").map(Number);
  return { y, m, n };
};
const date = (d: Day) => {
  const { y, m, n } = parts(d);
  return `${n} ${months[m - 1]} ${y}`;
};
const day = (d: Day) => {
  const { y, m, n } = parts(d);
  return `${weekdays[new Date(Date.UTC(y, m - 1, n)).getUTCDay()]} ${n} ${months[m - 1]}`;
};

const badges: Record<Standing | "missing", { text: string; tone: Tone }> = {
  valid: { text: "valid", tone: "ok" },
  during: { text: "expires during job", tone: "warn" },
  before: { text: "expires before job", tone: "bad" },
  expired: { text: "expired", tone: "bad" },
  missing: { text: "missing", tone: "bad" },
};

const chips: Record<Chip, { text: string; tone: Tone }> = {
  valid: { text: "valid", tone: "ok" },
  expiring: { text: "expires during job", tone: "warn" },
  not_valid: { text: "not valid", tone: "bad" },
};

const until: Record<Standing, (d: Day) => string> = {
  valid: (d) => `expires ${date(d)}`,
  during: (d) => `expires ${day(d)}, during the job`,
  before: (d) => `expires ${day(d)}, before the job starts`,
  expired: (d) => `expired ${date(d)}`,
};

const sheet = (s: SeatDocuments) => `documents-${s.worker}`;

const button = (id: string, label: string, action: string, values: Record<string, string>, primary = false): Block => ({
  type: "button",
  id,
  label,
  action,
  values,
  ...(primary ? { style: "primary" as const } : {}),
});

const view = (d: Version | Held): Block => (d.link ? { type: "button", id: `view-${d.id}`, label: "View", tap: { url: d.link } } : button(`view-${d.id}`, "View", "document-view", { document: d.id }));

const masked = (n: string) => {
  const chars = [...n];
  return `••••${chars.length > 4 ? chars.slice(-4).join("") : ""}`;
};

const file = (d: Version | Held) => [d.link ? "linked file" : d.file, ...(d.number ? [`No. ${masked(d.number)}`] : []), ...(d.issued ? [`issued ${date(d.issued)}`] : [])].join(" · ");

const line = (h: Held) => `${file(h)} · added ${date(h.added)} · ${h.expires ? until[h.standing](h.expires) : "no expiry"}`;

const subtitle = (h: Held) => (h.standing === "valid" ? line(h) : { text: line(h), tone: badges[h.standing].tone });

const earlier = (h: Held): Block => ({
  type: "card",
  id: `earlier-${h.id}`,
  fold: { line: `Earlier versions (${h.earlier.length})` },
  blocks: h.earlier.map((v) => ({
    type: "card",
    id: `version-${v.id}`,
    title: `Replaced by ${v.replacedBy}, ${date(v.replacedAt)}`,
    subtitle: `${file(v)} · added ${date(v.added)} · ${v.expires ? `expired ${date(v.expires)}` : "no expiry"}`,
    buttons: [view(v)],
  })),
});

const acted = (h: Held | null, buttons: Block[]) => {
  if (h?.earlier.length) return { blocks: [{ type: "card" as const, id: `acts-${h.id}`, buttons }, earlier(h)] };
  return buttons.length ? { buttons } : {};
};

const writes = (s: SeatDocuments, n: Needed): Block[] => {
  if (!s.write) return [];
  const h = n.held;
  if (!h) return [button(`upload-${n.key}`, "Upload", "document-upload", { worker: s.worker, type: n.key }, true)];
  return [button(`replace-${h.id}`, "Replace", "document-replace", { document: h.id }, badges[h.standing].tone === "bad")];
};

const required = (s: SeatDocuments, n: Needed): Block => {
  const h = n.held;
  const standing = h ? h.standing : "missing";
  const buttons = [...(h ? [view(h)] : []), ...writes(s, n)];
  const none = s.write ? "No document yet." : "No document yet. Someone with the documents right can upload it.";
  return { type: "card", id: `need-${n.key}`, title: n.type, badge: badges[standing], subtitle: h ? subtitle(h) : { text: none, tone: "bad" }, ...acted(h, buttons) };
};

const other = (h: Held): Block => ({ type: "card", id: `other-${h.id}`, title: h.type, badge: badges[h.standing], subtitle: subtitle(h), ...acted(h, [view(h)]) });

const said = (n: Needed) => {
  const h = n.held;
  if (!h) return `${n.type} missing`;
  if (h.standing === "expired") return `${n.type} expired`;
  return `${n.type} ${until[h.standing](h.expires ?? "")}`;
};

const verdict = (s: SeatDocuments) => {
  const of = (n: Needed) => (n.held ? n.held.standing : "missing");
  const bad = s.needed.filter((n) => badges[of(n)].tone === "bad");
  const warn = s.needed.filter((n) => of(n) === "during");
  if (s.chip === "not_valid") return `Not valid: ${[...bad, ...warn].map(said).join("; ")}.`;
  if (s.chip === "expiring") return `Expires during the job: ${warn.map((n) => `${n.type} on ${day(n.held?.expires ?? "")}`).join("; ")}.`;
  return "Valid: every document this seat needs runs past the job's last day.";
};

/// A seat's row: the person, the seat's title and the document chip, which opens the popover.
export const chip = (s: SeatDocuments): Block => ({ type: "row", id: s.seat, title: s.name, subtitle: s.title, badge: chips[s.chip], tap: { sheet: sheet(s) }, accessory: "chevron" });

/// The seat's documents: the types it needs first, each with View and Replace or Upload when the caller may write, then the person's other documents, View only.
export const popover = (s: SeatDocuments, c: Checked): Block => ({
  type: "modal",
  id: sheet(s),
  title: `${s.name} · documents`,
  message: `${s.title} on ${c.job}. ${verdict(s)} Checked against the job's days, ${day(c.start)} to ${day(c.end)} ${parts(c.end).y}, UTC${c.zone}.`,
  blocks: [
    { type: "text", id: "required-head", markdown: `**Required for this seat (${s.needed.length})**` },
    ...s.needed.map((n) => required(s, n)),
    { type: "text", id: "other-head", markdown: `**Other documents (${s.other.length})**` },
    ...s.other.map(other),
  ],
  cancel: "Close",
});
