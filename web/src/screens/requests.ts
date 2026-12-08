import type { Block, Cell, Column, TableRow } from "@jirathip-dev/blocks";
import type { Entry } from "../screen.ts";
import { listed, type Fill, type Page } from "../shell.ts";

export type RequestStatus = "draft" | "submitted" | "approved" | "declined" | "withdrawn";

export type Line = { id: string; position: string; heads: number; hours: number; worker: string | null; team?: string | null; marked?: boolean };

export type Mark = { column: string; toggle: string };

export type Mine = { id: string; job: string; when: string; people: number; status: RequestStatus; issues?: number };

export type Decision = { by: string; when: string; note: string };

export type Issue = { id: string; text: string; by: string; on: string; done: boolean; request?: boolean; error?: string };

export type By = "position" | "team";

export type Bulk = { count: number; position: string; hours: number };

export type Request = {
  id: string | null;
  jobs: string[];
  job: string | null;
  run: string[];
  days: string[];
  status: RequestStatus;
  by: string;
  sent?: string;
  decided?: Decision;
  lines: Line[];
  positions: string[];
  people: string[];
  issues: Issue[];
  group?: By;
  bulk?: Bulk;
  added?: Bulk;
  failed?: string;
  mark?: Mark;
  mine: Mine[];
};

const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const utc = (iso: string) => new Date(`${iso}T00:00:00Z`);
const short = (iso: string) => `${weekdays[utc(iso).getUTCDay()]} ${utc(iso).getUTCDate()}`;
const long = (iso: string) => `${short(iso)} ${months[utc(iso).getUTCMonth()]} ${iso.slice(0, 4)}`;

const tones = { draft: "mute", submitted: "info", approved: "ok", declined: "warn", withdrawn: "mute" } as const;
const badged = { draft: "draft", submitted: "waiting", approved: "approved", declined: "declined", withdrawn: "withdrawn" } as const;

const pick = "Pick a job";
const noTeam = "No team";
const note = (id: string, markdown: string, tone?: "info" | "ok" | "warn" | "bad"): Block => ({ type: "text", id, markdown, ...(tone ? { tone } : {}) });
const slug = (g: string) => g.toLowerCase().replace(/\s+/g, "-");
const hrs = (n: number) => (Number.isInteger(n) ? `${n}` : n.toFixed(1));

type Unit = "h a day" | "h on site";

/// One crew row as both tables draw it: a person, or an unnamed place, with its position and team.
export type Crewed = { id: string; position: string; worker: string | null; team?: string | null };

/// The rows in groups, by position in the order they first come or by team with "No team" last, named rows first in each.
export const grouped = <T extends Crewed>(rows: T[], by: By): [string, T[]][] => {
  const key = (r: T) => (by === "team" ? (r.worker ? r.team : null) ?? noTeam : r.position);
  const order = [...new Set(rows.map(key))].sort((a, b) => Number(a === noTeam) - Number(b === noTeam));
  return order.map((g) => [g, rows.filter((r) => key(r) === g).sort((a, b) => Number(!a.worker) - Number(!b.worker))]);
};

/// A name, or the add-name cell of an unnamed row.
export const named = (r: Crewed): Cell => r.worker ?? { text: "＋ name", tone: "info" };

const planColumns = (mark: Mark | undefined): Column[] => [
  { id: "position", label: "Position", kind: "text", sort: false, phone: "title" },
  { id: "count", label: "Count", kind: "number", total: "sum", sort: false, phone: "hide" },
  { id: "hours", label: "Hours a day", kind: "number", total: "sum", sort: false, phone: "value" },
  { id: "name", label: "Name", kind: "text", sort: false, phone: "meta" },
  ...(mark ? [{ id: "mark", label: mark.column, kind: "tone", sort: false, phone: "tag" } satisfies Column] : []),
];

/// A crew as one table, one row a line, under a group row each, with a Total row; each row tapped opens it when `tap` is set.
export const crewTable = <T extends Crewed>(prefix: string, rows: T[], by: By, cells: (r: T) => Record<string, Cell>, columns: Column[], tap: boolean, id = `${prefix}-table`): Block => ({
  type: "table",
  id,
  filter: false,
  empty: "No one yet.",
  columns,
  rows: grouped(rows, by).flatMap(([g, rs]): TableRow[] => [
    { id: `${prefix}-g-${slug(g)}`, group: true, cells: { position: g } },
    ...rs.map((r) => ({ id: r.id, cells: cells(r), ...(tap ? { tap: { action: "line", values: { line: r.id } } } : {}) })),
  ]),
});

const lineTable = (prefix: string, lines: Line[], by: By, mark: Mark | undefined, tap = false): Block =>
  crewTable(
    prefix,
    lines,
    by,
    (l) => ({ position: l.position, count: l.heads, hours: l.heads * l.hours, name: named(l), ...(mark && l.marked ? { mark: { text: mark.column.toLowerCase(), tone: "info" } } : {}) }),
    planColumns(mark),
    tap,
  );

/// A bulk add: how many, position and hours, with one filled button, then the Undo of the last one when there was one.
export const bulkAdd = (prefix: string, positions: string[], at: Bulk, unit: Unit, added: Bulk | undefined): Block[] => [
  {
    type: "form",
    id: `${prefix}-bulk`,
    action: "lines-draft",
    fields: [
      { type: "text", name: "count", label: "How many", keyboard: "number", value: String(at.count) },
      { type: "picker", name: "position", label: "Position", options: positions, value: at.position },
      { type: "text", name: "hours", label: unit === "h on site" ? "Hours on site" : "Hours a day", keyboard: "number", value: hrs(at.hours) },
    ],
  },
  { type: "button", id: `${prefix}-bulk-add`, label: `Add ${at.count} × ${at.position} · ${hrs(at.hours)} h`, action: "lines-add", style: "primary" },
  ...undo(prefix, unit, added),
];

const undo = (prefix: string, unit: Unit, added: Bulk | undefined): Block[] =>
  added
    ? [
        { type: "toast", id: `${prefix}-added`, title: `Added ${added.count} × ${added.position} · ${hrs(added.hours)} ${unit}`, tone: "ok" },
        { type: "button", id: `${prefix}-undo`, label: "Undo", action: "lines-undo", style: "plain" },
      ]
    : [];

/// The By position / By team chips.
export const groupBy = (prefix: string, by: By): Block => ({
  type: "chips",
  id: `${prefix}-by`,
  name: "group-by",
  action: "lines-group",
  options: [
    { value: "position", label: "By position" },
    { value: "team", label: "By team" },
  ],
  selected: [by],
});

/// The confirmed Remove of one row.
export const removeLine = (r: Crewed, hours: number, unit: Unit): Block => ({
  type: "button",
  id: `line-${r.id}-remove`,
  label: "Remove this line",
  action: "line-remove",
  style: "destructive",
  values: { line: r.id },
  confirm: { title: "Remove this line?", message: `${r.worker ? `${r.worker}, ` : ""}${r.position} · ${hrs(hours)} ${unit}`, ok: "Remove", destructive: true },
});

/// The person picker of a row: its person first, then those free.
export const nameField = (r: Crewed, people: string[]) => ({ type: "picker" as const, name: "worker", label: "Name", options: r.worker ? [r.worker, ...people.filter((p) => p !== r.worker)] : people, value: r.worker ?? people[0] ?? "" });

const doc = (i: Issue) => `${i.request ? "Request · " : ""}${i.by} · ${i.on}`;

/// The Issues list: a tick box each, or "No issues.", and a new issue's line.
export const issueList = (prefix: string, issues: Issue[]): Block => ({
  type: "section",
  id: `${prefix}-issues`,
  header: "Issues",
  blocks: [
    {
      type: "card",
      id: `${prefix}-issue-card`,
      blocks: [
        issues.length
          ? {
              type: "config",
              id: `${prefix}-issue-list`,
              action: "issue-done",
              fields: issues.map((i) => ({ type: "toggle", as: "check", name: `issue-${i.id}`, label: i.text, doc: doc(i), value: i.done, ...(i.error ? { error: i.error } : {}) })),
            }
          : note(`${prefix}-issue-none`, "No issues."),
        { type: "form", id: `${prefix}-issue-new`, fields: [{ type: "text", name: "issue", label: "New issue", placeholder: "Need a crane" }], submit: { action: "issue-add", label: "Add" } },
      ],
    },
  ],
});

/// The open issues as a read-only list under a "Issues · N open" line, for an approval card.
export const openIssues = (prefix: string, issues: Issue[]): Block[] => {
  const open = issues.filter((i) => !i.done);
  return open.length
    ? [note(`${prefix}-issues-label`, `**Issues · ${open.length} open**`), { type: "list", id: `${prefix}-issues`, rows: open.map((i) => ({ type: "row", id: `${prefix}-${i.id}`, title: i.text, subtitle: doc(i) })) }]
    : [];
};

/// The open issues as a badge, when there are any.
export const issueBadge = (issues: Issue[]) => {
  const open = issues.filter((i) => !i.done).length;
  return open ? { badge: { text: open === 1 ? "1 open issue" : `${open} open issues`, tone: "warn" as const } } : {};
};

const head = (r: Request): Block => ({
  type: "form",
  id: "request-head",
  action: "request-head",
  fields: [
    { type: "picker", name: "job", label: "Job", options: r.job ? r.jobs : [pick], value: r.job ?? pick },
    { type: "text", name: "from", label: "First day", value: r.run[0] ? long(r.run[0]) : "" },
    { type: "text", name: "to", label: "Last day", value: r.run.at(-1) ? long(r.run.at(-1) ?? "") : "" },
  ],
});

const days = (r: Request): Block[] =>
  r.run.length
    ? [note("days-hint", "**Days**"), { type: "chips", id: "days", name: "days", action: "days", multi: true, options: r.run.map((d) => ({ value: d, label: short(d) })), selected: r.days }]
    : [];

const sheet = (r: Request, l: Line): Block =>
  l.worker
    ? {
        type: "modal",
        id: `line-${l.id}`,
        title: l.worker,
        blocks: [
          {
            type: "form",
            id: `line-${l.id}-form`,
            action: "line-change",
            fields: [
              { type: "picker", name: "line-position", label: "Position", options: r.positions, value: l.position },
              { type: "text", name: "line-hours", label: "Hours a day", keyboard: "number", value: hrs(l.hours) },
              ...(r.mark ? [{ type: "toggle", name: "mark", label: r.mark.toggle, value: l.marked ?? false } as const] : []),
            ],
          },
          removeLine(l, l.hours, "h a day"),
        ],
        done: { label: "Save", action: "line-change", values: { line: l.id } },
        cancel: "Cancel",
      }
    : {
        type: "modal",
        id: `line-${l.id}`,
        title: "Add a name",
        blocks: [
          note(`line-${l.id}-line`, `**${l.position} · ${hrs(l.hours)} h a day**`),
          { type: "form", id: `line-${l.id}-form`, action: "line-name", fields: [nameField(l, r.people)] },
          removeLine(l, l.hours, "h a day"),
        ],
        done: { label: "Add name", action: "line-name", values: { line: l.id } },
        cancel: "Cancel",
      };

const crew = (r: Request, by: By): Block => ({
  type: "section",
  id: "plan",
  header: "Planned crew",
  blocks: [
    ...bulkAdd("plan", r.positions, r.bulk ?? { count: 1, position: r.positions[0] ?? "", hours: 8 }, "h a day", r.added),
    ...(r.lines.length ? [groupBy("plan", by)] : []),
    lineTable("plan", r.lines, by, r.mark, true),
  ],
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

const confirmed = (id: string, label: string, ok: string, title: string): Block => ({
  type: "button",
  id,
  label,
  action: id,
  style: "destructive",
  confirm: { title, ok, destructive: true },
});

const mine = (r: Request): Block =>
  listed(
    "mine",
    "My plans",
    r.mine.map((m) => ({
      type: "row",
      id: m.id,
      title: m.job,
      subtitle: [m.when, `${m.people} people`, ...(m.issues ? [m.issues === 1 ? "1 open issue" : `${m.issues} open issues`] : [])].join(" · "),
      badge: { text: badged[m.status], tone: tones[m.status] },
      accessory: "chevron",
    })),
    "No plans yet.",
    true,
  );

const editable = (r: Request, by: By, fill: Fill): Block[] => {
  const form = [head(r), ...days(r), crew(r, by), issueList("request", r.issues)];
  switch (r.status) {
    case "submitted":
      return [
        steps(r),
        note("state", `**Waiting** · sent to ${r.sent ?? "an approver"}`, "info"),
        ...form,
        button("send", "Save and send again", "send", "primary"),
        confirmed("withdraw", "Withdraw", "Withdraw", "Withdraw this plan?"),
        ...fill("pack-request"),
      ];
    case "declined":
      return [
        steps(r),
        note("state", `**Declined** · ${r.decided ? `${r.decided.by}: ${r.decided.note}` : ""}`, "warn"),
        ...form,
        button("send", "Send again", "send", "primary"),
        ...fill("pack-request"),
      ];
    default:
      return [
        ...(r.id ? [steps(r)] : []),
        ...form,
        button("send", "Send for approval", "send", "primary"),
        ...(r.id ? [confirmed("discard", "Discard draft", "Discard", "Discard this draft?")] : []),
        ...fill("pack-request"),
      ];
  }
};

const final = (r: Request, by: By): Block[] => [
  steps(r),
  r.status === "approved" ? note("state", `**Approved** · ${r.decided?.by ?? "an approver"}, ${r.decided?.when ?? ""}`, "ok") : note("state", "**Withdrawn**"),
  { type: "section", id: "plan", header: "Planned crew", blocks: [lineTable("plan", r.lines, by, r.mark)] },
  ...(r.issues.length ? [{ type: "section", id: "request-issues", header: "Issues", blocks: openIssues("request", r.issues) } as const] : []),
  button("again", "New plan for this job", "again", "primary"),
];

/// The crew plan made before the day: the job, its days, its crew table and its issues while it can change, read only once approved or withdrawn.
export const request = (r: Request, fill: Fill, open: string | null): Page => {
  const by = r.group ?? "position";
  const line = r.lines.find((l) => l.id === open);
  return {
    title: "Crew plan",
    ...(r.status === "draft" ? { actions: [{ action: "save", label: "Save draft" }] } : {}),
    blocks: [
      ...(r.failed ? [note("save-failed", `**Not saved:** ${r.failed}`, "bad")] : []),
      ...(r.status === "approved" || r.status === "withdrawn" ? final(r, by) : editable(r, by, fill)),
      mine(r),
      ...(line && r.status !== "approved" && r.status !== "withdrawn" ? [sheet(r, line)] : []),
    ],
  };
};

const none: Request = { id: null, jobs: [], job: null, run: [], days: [], status: "draft", by: "", lines: [], positions: [], people: [], issues: [], mine: [] };

export const screen: Entry<Request> = {
  none,
  page: (r, at) => request(r, at.fill, at.which),
  act: (a, at) => {
    const line = a.values?.["line"];
    return a.action === "line" && typeof line === "string" ? { open: `${at.path}?which=${line}` } : undefined;
  },
};
