import type { Block } from "@jirathip-dev/blocks";
import type { Entry } from "../screen.ts";
import { listed, type Fill, type Page } from "../shell.ts";

export type RequestStatus = "draft" | "submitted" | "approved" | "declined" | "withdrawn";

export type Line = { id: string; position: string; heads: number; hours: number; worker: string | null; marked?: boolean };

export type Mark = { column: string; toggle: string };

export type Mine = { id: string; job: string; when: string; people: number; status: RequestStatus };

export type Decision = { by: string; when: string; note: string };

export type Request = {
  id: string | null;
  jobs: string[];
  job: string | null;
  run: string[];
  days: string[];
  note: string;
  status: RequestStatus;
  by: string;
  sent?: string;
  decided?: Decision;
  lines: Line[];
  positions: string[];
  people: string[];
  mark?: Mark;
  mine: Mine[];
};

const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const utc = (iso: string) => new Date(`${iso}T00:00:00Z`);
const short = (iso: string) => `${weekdays[utc(iso).getUTCDay()]} ${utc(iso).getUTCDate()}`;
const long = (iso: string) => `${short(iso)} ${months[utc(iso).getUTCMonth()]} ${iso.slice(0, 4)}`;
const month = (iso: string) => months[utc(iso).getUTCMonth()];

const daysSaid = (days: string[], and = true): string => {
  const said = days.map(short);
  const last = days.at(-1);
  const joined = and && said.length > 1 ? `${said.slice(0, -1).join(", ")} and ${said.at(-1)}` : said.join(", ");
  return last ? `${joined} ${month(last)}` : "";
};

const tones = { draft: "mute", submitted: "info", approved: "ok", declined: "warn", withdrawn: "mute" } as const;
const badged = { draft: "draft", submitted: "waiting", approved: "approved", declined: "declined", withdrawn: "withdrawn" } as const;

const pick = "Pick a job";
const anyone = "Anyone";
const unpaid = "Nothing is on the plan before approval. Hours are recorded, never paid.";
const seatsOf = (l: Line) => (l.worker ? 1 : l.heads);
const became = (l: Line) => {
  if (l.worker) return "1 seat, filled";
  return l.heads > 1 ? `${l.heads} open seats` : "1 open seat";
};
const note = (id: string, markdown: string, tone?: "info" | "ok" | "warn" | "bad"): Block => ({ type: "text", id, markdown, ...(tone ? { tone } : {}) });

/// The lines as one table: position, how many, hours a day, who, the pack's mark when one is installed, and what each became once approved.
export const lineTable = (id: string, lines: Line[], mark: Mark | undefined, o: { tap?: boolean; became?: boolean } = {}): Block => ({
  type: "table",
  id,
  columns: [
    { id: "position", label: "Position", kind: "text", phone: "title", sort: false },
    { id: "heads", label: "How many", kind: "number", phone: "value", sort: false },
    { id: "hours", label: "h/day", kind: "number", phone: "meta", sort: false },
    { id: "who", label: "Who", kind: "text", phone: "meta", sort: false },
    ...(mark ? [{ id: "mark", label: mark.column, kind: "tone", phone: "tag", sort: false } as const] : []),
    ...(o.became ? [{ id: "became", label: "Became", kind: "text", phone: "meta", sort: false } as const] : []),
  ],
  filter: false,
  rows: lines.map((l) => ({
    id: l.id,
    cells: {
      position: l.position,
      heads: seatsOf(l),
      hours: l.hours,
      who: l.worker ?? "anyone",
      ...(mark && l.marked ? { mark: { text: mark.column.toLowerCase(), tone: "info" } } : {}),
      ...(o.became ? { became: became(l) } : {}),
    },
    ...(o.tap ? { tap: { action: "line", values: { line: l.id } } } : {}),
  })),
  empty: "No one asked for yet. Add a line: a position, how many, and their hours a day.",
});

/// What the lines become: seats, days and hours, labelled `Becomes` or `Became`, each id under the prefix.
export const becomes = (prefix: string, lines: Line[], days: number, label = "Becomes"): Block[] => [
  note(`${prefix}-label`, `**${label}**`),
  {
    type: "stat",
    id: `${prefix}-stat`,
    label,
    items: [
      { label: "seats", value: lines.reduce((n, l) => n + seatsOf(l), 0) },
      { label: "days", value: days },
      { label: "h", value: lines.reduce((n, l) => n + seatsOf(l) * l.hours, 0) * days },
    ],
  },
];

/// A note as a quote, signed under it.
export const quote = (id: string, by: string, text: string): Block => ({
  type: "text",
  id,
  parts: [
    { part: "quote", spans: [{ text }] },
    { part: "para", spans: [{ text: by, italic: true }] },
  ],
});

const head = (r: Request): Block => ({
  type: "form",
  id: "request-head",
  action: "request-head",
  fields: [
    { type: "picker", name: "job", label: "Job", options: r.job ? r.jobs : [pick], value: r.job ?? pick },
    { type: "text", name: "from", label: "First day", value: r.run[0] ? long(r.run[0]) : "", placeholder: "day" },
    { type: "text", name: "to", label: "Last day", value: r.run.at(-1) ? long(r.run.at(-1) ?? "") : "", placeholder: "day, or the first day again" },
  ],
});

const days = (r: Request): Block[] =>
  r.run.length
    ? [
        note("days-hint", "**Days asked** · tap a day to leave it out"),
        { type: "chips", id: "days", name: "days", action: "days", multi: true, options: r.run.map((d) => ({ value: d, label: short(d) })), selected: r.days },
      ]
    : [];

const opened = (r: Request, l: Line): Block[] => [
  {
    type: "form",
    id: `${l.id}-form`,
    action: "line",
    fields: [
      { type: "picker", name: "position", label: "Position", options: r.positions, value: l.position },
      { type: "text", name: "heads", label: "How many", keyboard: "number", value: String(seatsOf(l)) },
      { type: "text", name: "hours", label: "Hours a day", keyboard: "number", value: String(l.hours) },
      { type: "picker", name: "worker", label: "Person", options: [anyone, ...r.people], value: l.worker ?? anyone },
      ...(r.mark ? [{ type: "toggle", name: "mark", label: r.mark.toggle, value: l.marked ?? false } as const] : []),
    ],
  },
  note(`${l.id}-hint`, "Naming a person asks for that one person, so How many becomes 1."),
  { type: "button", id: `${l.id}-done`, label: "Done", action: "line", style: "primary" },
  { type: "button", id: `${l.id}-remove`, label: "Remove this line", action: "line-remove", style: "destructive" },
];

const lines = (r: Request, open: string | null): Block => {
  const editing = r.lines.find((l) => l.id === open);
  const shown = r.lines.filter((l) => l !== editing);
  const summed = r.lines.length ? [...becomes("becomes", r.lines, r.days.length), note("plan-note", unpaid)] : [];
  return {
    type: "section",
    id: "lines",
    header: "People asked for",
    blocks: editing
      ? [...opened(r, editing), lineTable("line-table", shown, r.mark, { tap: true }), ...summed]
      : [lineTable("line-table", shown, r.mark, { tap: true }), ...summed, { type: "button", id: "add-line", label: "Add a line", action: "line-add", style: "plain" }],
  };
};

const noted = (r: Request): Block => ({
  type: "form",
  id: "request-note",
  action: "request-note",
  fields: [{ type: "text", name: "note", label: "Note for the approver", value: r.note, placeholder: "Anything the approver should know" }],
});

const stepOf = { draft: "draft", submitted: "waiting", approved: "decided", declined: "decided", withdrawn: "decided" } as const;

const steps = (r: Request): Block => ({
  type: "steps",
  id: "request-steps",
  current: stepOf[r.status],
  ...(r.status === "approved" ? { done: true } : {}),
  steps: [
    { id: "draft", label: "Draft" },
    { id: "waiting", label: "Waiting" },
    { id: "decided", label: "Decided" },
  ],
});

const button = (id: string, label: string, action: string, style: "primary" | "destructive"): Block => ({ type: "button", id, label, action, style });

const confirmed = (id: string, label: string, ok: string, title: string, message: string): Block => ({
  type: "button",
  id,
  label,
  action: id,
  style: "destructive",
  confirm: { title, message, ok, destructive: true },
});

const mine = (r: Request): Block =>
  listed(
    "mine",
    "My requests",
    r.mine.map((m) => ({ type: "row", id: m.id, title: m.job, subtitle: `${m.when} · ${m.people} people`, badge: { text: badged[m.status], tone: tones[m.status] }, accessory: "chevron" })),
    "Requests you save or send appear here.",
    true,
  );

const editable = (r: Request, open: string | null, fill: Fill): Block[] => {
  const form = [head(r), ...days(r), lines(r, open), noted(r)];
  switch (r.status) {
    case "submitted":
      return [
        steps(r),
        note("state", `Sent to ${r.sent ?? "an approver"}. Waiting for approval. Changing it sends it again, and the approver sees the new one.`, "info"),
        ...form,
        button("send", "Save and send again", "send", "primary"),
        confirmed("withdraw", "Withdraw", "Withdraw", "Withdraw this request?", "The approver no longer sees it. Nothing was on the plan, so nothing changes there."),
        ...fill("pack-request"),
      ];
    case "declined":
      return [
        steps(r),
        note("state", "**Declined.** Change it and send it again.", "warn"),
        ...(r.decided ? [quote("decline-note", `${r.decided.by}, ${r.decided.when}`, r.decided.note)] : []),
        ...form,
        button("send", "Send again", "send", "primary"),
        ...fill("pack-request"),
      ];
    default:
      return [
        ...(r.id ? [steps(r)] : []),
        ...form,
        button("send", "Send for approval", "send", "primary"),
        ...(r.id ? [confirmed("discard", "Discard draft", "Discard", "Discard this draft?", "It was never sent, so nothing else changes.")] : []),
        ...fill("pack-request"),
      ];
  }
};

const final = (r: Request): Block[] => {
  const seats = r.lines.reduce((n, l) => n + seatsOf(l), 0);
  const state =
    r.status === "approved"
      ? note("state", `**Approved** by ${r.decided?.by ?? "an approver"}, ${r.decided?.when ?? ""}. ${seats} seats are on the plan for ${r.job ?? ""} on ${daysSaid(r.days)}. An approved request does not change: ask again for more, or ask the planner.`, "ok")
      : note("state", "**Withdrawn.** Nothing was on the plan, so nothing changed there.");
  return [
    steps(r),
    state,
    {
      type: "section",
      id: "asked",
      header: "Asked",
      blocks: [
        lineTable("asked-table", r.lines, r.mark, { became: r.status === "approved" }),
        ...becomes("became", r.lines, r.days.length, r.status === "approved" ? "Became" : "Becomes"),
        ...(r.note ? [quote("asked-note", `${r.by}, to the approver`, r.note)] : []),
      ],
    },
    button("again", "New request for this job", "again", "primary"),
  ];
};

/// The manpower request on the phone: the job, its days and its lines while it can change, read only once approved or withdrawn.
export const request = (r: Request, fill: Fill, open: string | null): Page => ({
  ...(r.status === "draft" ? { actions: [{ action: "save", label: "Save draft" }] } : {}),
  blocks: [...(r.status === "approved" || r.status === "withdrawn" ? final(r) : editable(r, open, fill)), mine(r)],
});

const none: Request = { id: null, jobs: [], job: null, run: [], days: [], note: "", status: "draft", by: "", lines: [], positions: [], people: [], mine: [] };

export const screen: Entry<Request> = {
  none,
  page: (r, at) => request(r, at.fill, at.which),
  act: (a, at) => {
    const line = a.values?.["line"];
    return a.action === "line" && typeof line === "string" ? { open: `${at.path}?which=${line}` } : undefined;
  },
};
