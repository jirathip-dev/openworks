import type { Block } from "@jirathip-dev/blocks";
import type { Entry } from "../screen.ts";
import type { Fill, Page } from "../shell.ts";

export const conditions = ["clear", "rain", "wind", "heat"] as const;

export type Condition = (typeof conditions)[number];

export type Decided = "sent" | "approved" | "returned" | "voided";

export type OnSite = { id: string; person: string; hours: string };

export type Photo = { id: string; name: string; src: string; marks?: number; after?: boolean };

export type Earlier = { id: string; day: string; job: string; status: Decided };

export type PlanTask = { id: string; name: string; starts: string | null; ends: string | null; planned: string; note: string | null };

export type TomorrowPlan = { tasks: PlanTask[]; note: string };

export type DailyReport = {
  jobs: string[];
  job: string | null;
  day: string;
  condition: Condition | null;
  crew: string[];
  people: OnSite[];
  photos: Photo[];
  done: string;
  issues: string;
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

export const report = (r: DailyReport, fill: Fill): Page => ({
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
    {
      type: "lines",
      id: "people",
      name: "people",
      label: "Who was on site",
      add: "Add person",
      columns: [
        { type: "picker", name: "person", label: "Person", options: r.crew },
        { type: "text", name: "hours", label: "Hours", keyboard: "number" },
      ],
      items: r.people.map((p) => ({ id: p.id, values: { person: p.person, hours: p.hours } })),
      sum: ["hours"],
      empty: "No one added yet.",
    },
    { type: "form", id: "report-photos", action: "add-photos", fields: [{ type: "upload", name: "photos", label: "Photos", many: true, capture: true, accept: ["image"], files: r.photos }] },
    ...marked(r.photos),
    {
      type: "form",
      id: "report-body",
      action: "send-report",
      fields: [
        { type: "text", name: "done", label: "Work done", value: r.done, placeholder: "What the crew did" },
        { type: "text", name: "issues", label: "Delays or issues", value: r.issues, placeholder: "What held the work up" },
        { type: "toggle", name: "safe", label: "Site left safe", value: r.safe },
      ],
    },
    ...(r.plan ? [tomorrow(r.plan, r.day)] : []),
    { type: "button", id: "send", label: "Send for approval", action: "send-report", style: "primary" },
    ...fill("pack-report"),
    earlier(r.earlier),
  ],
});

export const screen: Entry<DailyReport | null> = {
  none: null,
  page: (r, at) => (r ? report(r, at.fill) : { blocks: [] }),
};
