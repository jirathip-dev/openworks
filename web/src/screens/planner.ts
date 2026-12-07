import type { Action, Answer, Block, Tone } from "@jirathip-dev/blocks";
import { chip, contents, expiring, jobDays, open, picker, popover, requiredBox, requiredSection, requirement, type OpenSeat, type Required, type Requirements, type SeatDocuments } from "../documents.ts";
import type { Entry } from "../screen.ts";
import type { Fill, Page } from "../shell.ts";

export type Day = string;

export type Crew = { id: string; name: string; lead: string; size: number };

export type Status = "planned" | "on site" | "behind" | "done";

export type Job = { id: string; title: string; project: string; site: string; crew: string | null; start: Day; end: Day; status: Status; done: number; mark?: Tone; documents?: Requirements };

export type Stage = "plan" | "order" | "site" | "report" | "ok";

export type Hours = { person: string; day: Day; hours: number };

type Built = "building" | { failed: string };

export type Seated = { zone: string; seats: (SeatDocuments | OpenSeat)[]; pdf?: Built };

export type Opened = { job: Job; stage: Stage; order?: string; since?: Day; equipment: string[]; reports: number; planned: number; hours: Hours[]; documents?: Seated; required?: Required };

export type Plan = { from: Day; to: Day; off: Day[]; crews: Crew[]; sites: string[]; jobs: Job[]; open?: Opened };

export type Ask = { view: "timeline"; panel?: "new" | { job: string } } | { view: "month"; day?: Day } | { view: "table" };

const DAY = 86_400_000;
const at = (d: Day) => Date.parse(`${d}T00:00:00Z`);
const day = (t: number): Day => new Date(t).toISOString().slice(0, 10);
const span = (from: Day, to: Day): Day[] => Array.from({ length: (at(to) - at(from)) / DAY + 1 }, (_, i) => day(at(from) + i * DAY));
const part = (d: Day, o: Intl.DateTimeFormatOptions) => new Date(at(d)).toLocaleDateString("en-GB", { timeZone: "UTC", ...o });
const short = (d: Day) => part(d, { day: "numeric", month: "short" });
const weekday = (d: Day) => part(d, { weekday: "short" });
const days = (start: Day, end: Day) => (start === end ? short(start) : `${short(start)} to ${short(end)}`);
const dated = (d: Day) => `${weekday(d)} ${short(d)}`;
const between = (start: Day, end: Day) => (start === end ? dated(start) : `${dated(start)} to ${dated(end)}`);
const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
const hours = (n: number) => `${n} h`;
const covers = (j: Job, d: Day) => j.start <= d && d <= j.end;
const columns = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

const views = [
  { value: "timeline", label: "Timeline" },
  { value: "month", label: "Month" },
  { value: "table", label: "Table" },
];
const chips = (view: Ask["view"]): Block => ({
  type: "chips",
  id: "view",
  name: "view",
  action: "view",
  options: views,
  selected: [view],
});

const status: Record<Status | "no crew", Tone> = { planned: "info", "on site": "working", behind: "warn", done: "ok", "no crew": "bad" };
const standing = (j: Job): Status | "no crew" => (j.crew === null && j.status !== "done" ? "no crew" : j.status);
const shade = (j: Job): Tone | undefined => j.mark ?? (standing(j) === "planned" || standing(j) === "on site" ? undefined : status[standing(j)]);

const bar = (j: Job) => {
  const tone = shade(j);
  return { id: j.id, start: j.start, end: j.end, label: j.title, ...(j.done > 0 ? { progress: j.done } : {}), ...(tone ? { tone } : {}), ...(j.status === "done" ? { fixed: true } : {}) };
};

const timeline = (p: Plan): Block => {
  const shown = p.jobs.filter((j) => j.start <= p.to && j.end >= p.from);
  const free = shown.filter((j) => j.crew === null);
  const off = p.off.filter((d) => p.from <= d && d <= p.to);
  const named = off.map((d) => `${weekday(d)} ${short(d)}`);
  const holiday = named.length ? ` · ${named.join(", ")} ${named.length === 1 ? "is a holiday" : "are holidays"}` : "";
  const gesture = { action: "schedule", name: "bar" };
  return {
    type: "timeline",
    id: "plan",
    title: `${days(p.from, p.to)}${holiday}`,
    from: p.from,
    to: p.to,
    off,
    tracks: p.crews.length
      ? [
          ...p.crews.map((c) => ({ id: c.id, title: c.name, subtitle: `${c.lead} · ${c.size}`, bars: shown.filter((j) => j.crew === c.id).map(bar) })),
          { id: "un", title: "Unassigned", subtitle: count(free.length, "job"), bars: free.map(bar) },
        ]
      : [],
    empty: "No crews yet, so nothing to plan. Add a crew, then drag across its row to plan a job.",
    move: gesture,
    stretch: gesture,
    draw: gesture,
  };
};

const figures = (p: Plan): Block => {
  const free = p.jobs.filter((j) => j.crew === null).length;
  const booked = p.crews.filter((c) => p.jobs.some((j) => j.crew === c.id)).length;
  return {
    type: "stat",
    id: "figures",
    items: [
      { label: "jobs", value: p.jobs.length },
      { label: "unassigned", value: free, ...(free ? { tone: "bad" as const } : {}) },
      { label: "crews booked", value: `${booked} of ${p.crews.length}` },
    ],
  };
};

const fact = (id: string, title: string, value: string, extra = {}) => ({ type: "row" as const, id, title, value, ...extra });

const form = (p: Plan): Block => ({
  type: "section",
  id: "job",
  header: "New job",
  side: true,
  blocks: [
    {
      type: "form",
      id: "job-form",
      action: "create-job",
      fields: [
        { type: "text", name: "title", label: "Job", value: "", placeholder: "What is to be done" },
        { type: "picker", name: "site", label: "Site", options: ["Pick a site", ...p.sites], value: "Pick a site" },
        { type: "picker", name: "crew", label: "Crew", options: ["Pick a crew", ...p.crews.map((c) => c.name)], value: "Pick a crew" },
        { type: "text", name: "start", label: "Start", value: "", placeholder: "day" },
        { type: "text", name: "end", label: "End", value: "", placeholder: "day" },
      ],
    },
    { type: "button", id: "plan-job", label: "Plan job", action: "create-job", style: "primary" },
    { type: "text", id: "job-hint", markdown: "Equipment, orders, reports and hours appear here once the job is planned." },
  ],
});

const stages: { id: Stage; label: string }[] = [
  { id: "plan", label: "Planned" },
  { id: "order", label: "Ordered" },
  { id: "site", label: "On site" },
  { id: "report", label: "Reported" },
  { id: "ok", label: "Approved" },
];

const vacant = (s: SeatDocuments | OpenSeat): s is OpenSeat => "candidates" in s;

const pdf = (j: Job, d: Seated): Block[] => [
  d.pdf === "building"
    ? { type: "text", id: "crew-documents-pdf", text: "Building PDF…" }
    : { type: "button", id: "crew-documents-pdf", label: "Crew documents PDF", action: "crew-documents-pdf", values: { job: j.id } },
  ...(typeof d.pdf === "object" ? [{ type: "text" as const, id: "crew-documents-failed", text: `The PDF was not built: ${d.pdf.failed}. Try again.`, tone: "bad" as const }] : []),
  { type: "text", id: "crew-documents-note", text: contents(d.seats.filter((s): s is SeatDocuments => !vacant(s)), j.start) },
];

const seated = (crew: string, j: Job, d: Seated | undefined): Block[] =>
  d?.seats.length
    ? [
        {
          type: "section",
          id: "seats",
          header: `${crew} · seats`,
          blocks: [
            { type: "text", id: "seats-note", markdown: `Each seat's documents are judged on the job's days, ${jobDays(j.start, j.end)}. Tap a chip to see them${d.seats.some(vacant) ? ", or an open seat to pick someone" : ""}.` },
            { type: "list", id: "seat-rows", rows: d.seats.map((s) => (vacant(s) ? open(s) : chip(s))) },
            ...pdf(j, d),
          ],
        },
      ]
    : [];

const sheets = (o: Opened, org: string | null): Block[] => [
  ...(o.documents?.seats.map((s) => (vacant(s) ? picker(s, { job: o.job.title, start: o.job.start, end: o.job.end, org }) : popover(s, { job: o.job.title, start: o.job.start, end: o.job.end, zone: o.documents?.zone ?? "+00:00" }))) ?? []),
  ...(o.required?.write ? [requiredBox(o.job, o.required)] : []),
];

const facts = (p: Plan, o: Opened, fill: Fill): Block => {
  const j = o.job;
  const crew = p.crews.find((c) => c.id === j.crew);
  const subs: Partial<Record<Stage, string>> = { ...(o.order ? { order: o.order } : {}), ...(o.since ? { site: `since ${weekday(o.since)}` } : {}) };
  return {
    type: "section",
    id: "job",
    header: j.title,
    side: true,
    blocks: [
      { type: "steps", id: "job-steps", current: o.stage, steps: stages.map((s) => ({ ...s, ...(subs[s.id] ? { sub: subs[s.id] } : {}) })) },
      {
        type: "list",
        id: "job-facts",
        rows: [
          fact("f1", "Project", j.project),
          fact("f2", "Site", j.site),
          fact("f3", "Crew", crew ? `${crew.name} · ${crew.size}` : "Unassigned"),
          fact("f4", "Days", between(j.start, j.end)),
          fact("f5", "Equipment", o.equipment.join(", ") || "None"),
          fact("f6", "Reports", `${o.reports} of ${span(j.start, j.end).length}`, { tap: { open: `/jobs/${j.id}/reports` }, accessory: "chevron" }),
        ],
      },
      ...(o.required ? [requiredSection(o.required)] : []),
      ...seated(crew?.name ?? "Crew", j, o.documents),
      ...fill("pack-job"),
      { type: "button", id: "open-order", label: "Open job order", action: "open-order" },
      { type: "button", id: "edit-job", label: "Edit job", action: "edit-job", style: "primary" },
    ],
  };
};

const sum = (hs: Hours[]) => hs.reduce((n, h) => n + h.hours, 0);

const worked = (p: Plan, o: Opened): Block => {
  const dates = span(o.job.start, o.job.end);
  const used = sum(o.hours);
  const left = o.planned - used;
  const size = p.crews.find((c) => c.id === o.job.crew)?.size ?? 1;
  const people = [...new Set(o.hours.map((h) => h.person))];
  return {
    type: "section",
    id: "hours",
    header: "Hours",
    side: true,
    blocks: [
      {
        type: "stat",
        id: "hours-figures",
        items: [
          { label: "planned, person-hours", value: hours(o.planned) },
          { label: "used", value: hours(used) },
          { label: "left", value: hours(left), tone: left < 0 ? "bad" : "ok" },
        ],
      },
      {
        type: "chart",
        id: "hours-days",
        chart: "combo",
        title: "Person-hours by day",
        format: "count",
        x: dates.map((d) => `${weekday(d)} ${Number(d.slice(8))}`),
        series: [
          { name: "used", as: "bar", values: dates.map((d) => sum(o.hours.filter((h) => h.day === d))) },
          { name: "planned", as: "line", dash: true, tone: "mute", values: dates.map(() => o.planned / dates.length) },
        ],
      },
      {
        type: "section",
        id: "hours-people",
        header: "By person",
        blocks: [
          {
            type: "list",
            id: "hours-people-rows",
            rows: people.map((name, i) => {
              const mine = o.hours.filter((h) => h.person === name);
              return { type: "row", id: `hp${i + 1}`, title: name, subtitle: count(new Set(mine.map((h) => h.day)).size, "day"), value: `${sum(mine)} of ${hours(o.planned / size)}` };
            }),
          },
        ],
      },
    ],
  };
};

const weeks = (from: Day): { name: string; days: Day[] }[] => {
  const first = `${from.slice(0, 8)}01`;
  const next = new Date(at(first));
  next.setUTCMonth(next.getUTCMonth() + 1);
  const last = day(next.getTime() - DAY);
  const monday = day(at(first) - ((new Date(at(first)).getUTCDay() + 6) % 7) * DAY);
  const sunday = day(at(last) + ((7 - new Date(at(last)).getUTCDay()) % 7) * DAY);
  const all = span(monday, sunday);
  return Array.from({ length: all.length / 7 }, (_, i) => ({ name: short(day(at(monday) + i * 7 * DAY)), days: all.slice(i * 7, i * 7 + 7) }));
};

export const picked = (from: Day, row: string, column: string): Day | undefined => weeks(from).find((w) => w.name === row)?.days[columns.indexOf(column)];

const load = (n: number) => ({ value: n, label: String(n) });

const month = (p: Plan, pick?: Day): Block[] => {
  const shown = pick ?? p.from;
  const title = `${part(shown, { month: "long", year: "numeric" })}: jobs a day`;
  const on = pick ? p.jobs.filter((j) => covers(j, pick)) : [];
  const grid = p.jobs.length
    ? {
        grid: weeks(shown).map((w) => ({ name: w.name, cells: w.days.map((d) => (p.off.includes(d) ? { label: "off" } : load(p.jobs.filter((j) => covers(j, d)).length))) })),
        scale: { min: 0, max: p.crews.length + 1 },
        ...(pick ? { selected: { row: weeks(shown).find((w) => w.days.includes(pick))?.name ?? "", column: weekday(pick) } } : {}),
        tap: { action: "pick-day" },
      }
    : { grid: [], empty: "No jobs this month." };
  return [
    { type: "heat", id: "month", title, columns, ...grid },
    {
      type: "section",
      id: "day",
      header: pick ? `${weekday(pick)} ${short(pick)} · ${count(on.length, "job")}` : "This month",
      side: true,
      blocks: pick
        ? [
            {
              type: "list",
              id: "day-rows",
              rows: on.map((j, i) => ({
                type: "row",
                id: `m${i + 1}`,
                title: j.title,
                subtitle: `${p.crews.find((c) => c.id === j.crew)?.name ?? "Unassigned"}${j.documents ? expiring(j.documents) : ""}`,
                value: count(span(j.start, j.end).length, "day"),
                ...(j.documents ? { badge: requirement(j.documents, false) } : {}),
                tap: { open: `/jobs/${j.id}` },
              })),
            },
          ]
        : [
            { type: "list", id: "day-rows", rows: [] },
            { type: "text", id: "day-none", markdown: "Pick a day to see its jobs." },
          ],
    },
  ];
};

const tableColumns = [
  { id: "job", label: "Job", kind: "text", phone: "title", width: 20 },
  { id: "project", label: "Project", kind: "text", phone: "meta" },
  { id: "site", label: "Site", kind: "text", phone: "hide" },
  { id: "crew", label: "Crew", kind: "text", phone: "value" },
  { id: "days", label: "Days", kind: "text", phone: "hide", width: 24 },
  { id: "status", label: "Status", kind: "tone", phone: "tag" },
  { id: "documents", label: "Documents", kind: "tone", phone: "meta" },
  { id: "done", label: "Done", kind: "bar", unit: "%", digits: 0, max: 100, phone: "hide" },
] as const;

const table = (p: Plan): Block => ({
  type: "table",
  id: "jobs",
  title: "Jobs",
  columns: [...tableColumns],
  rows: [...p.jobs].sort((a, b) => a.start.localeCompare(b.start)).map((j) => ({
    id: j.id,
    cells: {
      job: j.title,
      project: j.project,
      site: j.site,
      crew: p.crews.find((c) => c.id === j.crew)?.name ?? "",
      days: between(j.start, j.end),
      status: { text: standing(j), tone: status[standing(j)] },
      ...(j.documents ? { documents: requirement(j.documents) } : {}),
      done: j.done,
    },
    tap: { open: `/jobs/${j.id}` },
  })),
  filter: true,
  ...(p.jobs.length
    ? {
        select: {
          actions: [
            { action: "assign", label: "assign crew" },
            { action: "shift", label: "move days" },
          ],
        },
        export: ["csv" as const, "xlsx" as const],
      }
    : { empty: "No jobs yet. Plan one on the timeline, or import them from a spreadsheet." }),
});

export const asked = (rest: string[]): Ask => {
  const [view, arg] = rest;
  if (view === "month") return arg && /^\d{4}-\d{2}-\d{2}$/.test(arg) ? { view, day: arg } : { view };
  if (view === "table") return { view };
  if (view === "new") return { view: "timeline", panel: "new" };
  if (view === "job" && arg) return { view: "timeline", panel: { job: arg } };
  return { view: "timeline" };
};

export const planner = (ask: Ask, p: Plan, fill: Fill, org: string | null = null): Page => {
  const actions = [{ action: "new-job", label: "New job" }];
  if (ask.view === "month") return { id: "planner-month", actions, blocks: [chips("month"), ...month(p, ask.day)] };
  if (ask.view === "table") return { id: "planner-table", actions, blocks: [chips("table"), table(p)] };
  if (ask.panel === "new") return { id: "planner-job", actions, blocks: [chips("timeline"), timeline(p), form(p)] };
  if (ask.panel && p.open?.job.id === ask.panel.job) return { id: "planner-job", actions, blocks: [chips("timeline"), timeline(p), facts(p, p.open, fill), worked(p, p.open), ...sheets(p.open, org)] };
  return { actions, blocks: [chips("timeline"), figures(p), timeline(p)] };
};

const steer = async (a: Action, ask: Ask, read: () => Promise<Plan | null>): Promise<Answer | undefined> => {
  const values = a.values ?? {};
  if (a.action === "new-job") return { open: "/planner/new" };
  if (a.action === "view") {
    const view = [values["view"]].flat()[0];
    if (view === "timeline") return { open: "/planner" };
    if (view === "month" || view === "table") return { open: `/planner/${view}` };
    return {};
  }
  if (a.action === "pick-day") {
    const from = ask.view === "month" && ask.day ? ask.day : (await read())?.from;
    const day = from && picked(from, String(values["row"]), String(values["column"]));
    return day ? { open: `/planner/month/${day}` } : {};
  }
  return undefined;
};

export const screen: Entry<Plan | null> = {
  none: null,
  page: (p, at) => (p ? planner(asked(at.rest), p, at.fill, at.shell.org) : { blocks: [] }),
  act: (a, at, read) => (read ? steer(a, asked(at.rest), read) : undefined),
};
