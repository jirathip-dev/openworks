import type { Block } from "@jirathip-dev/blocks";
import type { Screen } from "./shell.ts";

export const conditions = ["clear", "rain", "wind", "heat"] as const;

export type Condition = (typeof conditions)[number];

export type Decided = "sent" | "approved" | "returned" | "voided";

export type OnSite = { id: string; person: string; hours: string };

export type Photo = { id: string; name: string; src: string };

export type Earlier = { id: string; day: string; job: string; status: Decided };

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
};

const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

const dated = (iso: string) => {
  const d = new Date(`${iso}T00:00:00Z`);
  return `${weekdays[d.getUTCDay()]} ${d.getUTCDate()} ${months[d.getUTCMonth()]}`;
};

const tones = { sent: "info", approved: "ok", returned: "warn", voided: "bad" } as const;

const pick = "Pick a job";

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

export const report =
  (load: () => DailyReport | Promise<DailyReport>): Screen =>
  async (fill) => {
    const r = await load();
    return {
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
        { type: "button", id: "send", label: "Send for approval", action: "send-report", style: "primary" },
        ...fill("pack-report"),
        earlier(r.earlier),
      ],
    };
  };
