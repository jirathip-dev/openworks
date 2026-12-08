import type { Block, Cell, Column } from "@jirathip-dev/blocks";
import type { Entry } from "../screen.ts";
import type { Fill, Page } from "../shell.ts";
import { bulkAdd, crewTable, groupBy, issueList, nameField, named, removeLine, type Bulk, type By, type Crewed, type Issue } from "./requests.ts";

export const conditions = ["clear", "rain", "wind", "heat"] as const;

export type Condition = (typeof conditions)[number];

export type Decided = "sent" | "approved" | "returned" | "voided";

export type CrewRow = Crewed & { planned: number | null; worked: number; absent?: boolean };

export type Photo = { id: string; name: string; src: string; marks?: number; after?: boolean };

export type Earlier = { id: string; day: string; job: string; status: Decided };

export type PlanTask = { id: string; name: string; starts: string | null; ends: string | null; planned: string; note: string | null };

export type TomorrowPlan = { tasks: PlanTask[]; note: string };

export type DailyReport = {
  jobs: string[];
  job: string | null;
  day: string;
  condition: Condition | null;
  positions: string[];
  people: string[];
  rows: CrewRow[];
  planned: number;
  group?: By;
  bulk?: Bulk;
  added?: Bulk;
  photos: Photo[];
  done: string;
  issues: Issue[];
  safe: boolean;
  earlier: Earlier[];
  plan?: TomorrowPlan;
};

const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

const dated = (iso: string) => {
  const d = new Date(`${iso}T00:00:00Z`);
  return `${weekdays[d.getUTCDay()]} ${d.getUTCDate()} ${months[d.getUTCMonth()]}`;
};

const tones = { sent: "info", approved: "ok", returned: "warn", voided: "bad" } as const;

const pick = "Pick a job";

const thumb = (p: Photo, n: number): Block => ({
  type: "row",
  id: `photo-${p.id}`,
  title: `Photo ${n}`,
  subtitle: [p.name, ...(p.after ? ["has after"] : [])].join(" · "),
  ...(p.marks ? { badge: { text: `✎ ${p.marks}`, tone: "accent" as const } } : {}),
  tap: { open: `/reports/photo/${p.id}` },
  accessory: "chevron",
});

const marked = (photos: Photo[]): Block[] =>
  photos.some((p) => p.marks !== undefined) ? [{ type: "list", id: "report-photo-marks", rows: photos.map((p, i) => thumb(p, i + 1)) }] : [];

const label = (c: Condition) => c[0].toUpperCase() + c.slice(1);

const earlier = (rows: Earlier[]): Block => ({
  type: "section",
  id: "earlier",
  header: "Earlier reports",
  blocks: [
    { type: "list", id: "earlier-rows", rows: rows.map((r) => ({ type: "row", id: r.id, title: dated(r.day), subtitle: r.job, badge: { text: r.status, tone: tones[r.status] } })) },
    ...(rows.length ? [] : [{ type: "text", id: "earlier-none", markdown: "Reports you send appear here." } as const]),
  ],
  side: true,
});

const when = (t: PlanTask, day: string) => {
  if (!t.starts || !t.ends) return t.planned;
  return t.starts > day ? `${t.planned} · ${dated(t.starts)}` : `${t.planned} · planned ${dated(t.starts)} to ${dated(t.ends)}`;
};

const task = (t: PlanTask, day: string): Block => ({
  type: "config",
  id: `plan-${t.id}`,
  action: "save-plan",
  fields: [
    { type: "toggle", as: "check", name: `plan-${t.id}`, label: t.name, doc: when(t, day), value: t.note !== null },
    { type: "text", name: `note-${t.id}`, label: "Note", placeholder: "Note for this task (optional)", value: t.note ?? "", show: { get: `plan-${t.id}` } },
  ],
});

const tomorrow = (p: TomorrowPlan, day: string): Block => ({
  type: "section",
  id: "tomorrow",
  header: "Tomorrow plan",
  footer: `Tick the job's tasks to work next. Planned counts from this report's work day, ${dated(day)}.`,
  blocks: [
    {
      type: "section",
      id: "plan-tasks",
      header: "Tasks to work next",
      blocks: p.tasks.length ? p.tasks.map((t) => task(t, day)) : [{ type: "text", id: "plan-none", markdown: "This job has no tasks yet; add them in the planner." }],
    },
    { type: "form", id: "plan-note", action: "save-plan", fields: [{ type: "text", name: "plan-note", label: "Note for the plan", placeholder: "Anything the crew should know for the plan", value: p.note }] },
  ],
});

const hrs = (n: number) => (Number.isInteger(n) ? `${n}` : n.toFixed(1));

/// The report's crew columns: position, count, planned and worked hours, name and on site.
export const actualColumns: Column[] = [
  { id: "position", label: "Position", kind: "text", sort: false, phone: "title" },
  { id: "count", label: "Count", kind: "number", total: "sum", sort: false, phone: "hide" },
  { id: "planned", label: "Planned", kind: "number", unit: "h", total: "sum", sort: false, phone: "meta" },
  { id: "worked", label: "Worked", kind: "number", unit: "h", total: "sum", sort: false, phone: "value" },
  { id: "name", label: "Name", kind: "text", sort: false, phone: "meta" },
  { id: "site", label: "On site", kind: "tone", sort: false, phone: "tag" },
];

/// A report row's cells: planned only when the plan had it, worked 0 when absent.
export const actualCells = (r: CrewRow): Record<string, Cell> => ({
  position: r.position,
  count: 1,
  ...(r.planned !== null ? { planned: r.planned } : {}),
  worked: r.absent ? 0 : r.worked,
  name: named(r),
  site: r.absent ? { text: "Absent", tone: "bad" } : { text: "Present", tone: "ok" },
});

const fillCard = (r: DailyReport): Block[] =>
  r.rows.length || !r.planned
    ? []
    : [{ type: "card", id: "people-fill-card", blocks: [{ type: "text", id: "people-fill-note", markdown: `Plan: ${r.planned} people` }], buttons: [{ type: "button", id: "people-fill", label: "Fill from the plan", action: "fill", style: "primary" }] }];

const worked = (r: DailyReport, by: By): Block => ({
  type: "section",
  id: "people",
  header: "Worked crew",
  blocks: [
    ...fillCard(r),
    ...bulkAdd("people", r.positions, r.bulk ?? { count: 1, position: r.positions[0] ?? "", hours: 8 }, "h on site", r.added),
    ...(r.rows.length ? [groupBy("people", by)] : []),
    crewTable("people", r.rows, by, actualCells, actualColumns, true),
  ],
});

const sheet = (r: DailyReport, row: CrewRow): Block => ({
  type: "modal",
  id: `line-${row.id}`,
  title: row.worker ?? row.position,
  blocks: [
    { type: "text", id: `line-${row.id}-line`, markdown: `**${row.position}** · planned ${row.planned !== null ? `${hrs(row.planned)} h` : "none"}` },
    {
      type: "form",
      id: `line-${row.id}-form`,
      fields: [
        { type: "picker", name: "site", label: "On site", options: ["Present", "Absent"], value: row.absent ? "Absent" : "Present" },
        { type: "text", name: "line-hours", label: "Worked", keyboard: "number", value: hrs(row.absent ? 0 : row.worked) },
        nameField(row, r.people),
      ],
    },
    removeLine(row, row.worked, "h on site"),
  ],
  done: { label: "Save", action: "line-change", values: { line: row.id } },
  cancel: "Cancel",
});

/// The daily report, what was worked at the end of the day: its crew against the plan, photos, work done and issues.
export const report = (r: DailyReport, fill: Fill, open: string | null = null): Page => {
  const by = r.group ?? "position";
  const row = r.rows.find((x) => x.id === open);
  return {
    title: "Daily report · Actual",
    actions: [{ action: "save-draft", label: "Save draft" }],
    blocks: [
      {
        type: "form",
        id: "report-head",
        action: "report-head",
        fields: [
          { type: "picker", name: "job", label: "Job", options: r.jobs.length ? r.jobs : [pick], value: r.job ?? pick },
          { type: "text", name: "day", label: "Day", value: `${dated(r.day)} ${r.day.slice(0, 4)}` },
        ],
      },
      { type: "chips", id: "conditions", name: "conditions", action: "conditions", options: conditions.map((c) => ({ value: c, label: label(c) })), selected: [r.condition ?? ""] },
      worked(r, by),
      { type: "form", id: "report-photos", action: "add-photos", fields: [{ type: "upload", name: "photos", label: "Photos", many: true, capture: true, accept: ["image"], files: r.photos }] },
      ...marked(r.photos),
      { type: "form", id: "report-body", action: "send-report", fields: [{ type: "text", name: "done", label: "Work done", value: r.done }] },
      issueList("report", r.issues),
      { type: "config", id: "report-safe", action: "send-report", fields: [{ type: "toggle", name: "safe", label: "Site left safe", value: r.safe }] },
      ...(r.plan ? [tomorrow(r.plan, r.day)] : []),
      { type: "button", id: "send", label: "Send for approval", action: "send-report", style: "primary" },
      ...fill("pack-report"),
      earlier(r.earlier),
      ...(row ? [sheet(r, row)] : []),
    ],
  };
};

export const screen: Entry<DailyReport | null> = {
  none: null,
  page: (r, at) => (r ? report(r, at.fill, at.which) : { blocks: [] }),
  act: (a, at) => {
    const line = a.values?.["line"];
    return a.action === "line" && typeof line === "string" ? { open: `${at.path}?which=${line}` } : undefined;
  },
};
