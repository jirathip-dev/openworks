import type { Block, Tile } from "@jirathip-dev/blocks";
import type { Entry } from "../screen.ts";
import { listed, type Fill, type Page } from "../shell.ts";

export type MyJob = { job: string; title: string; project: string; crew: string; at: string; onSite: boolean };

export type Due = { job: string; title: string; crew: string; by: string; late: boolean };

export type Ask = { id: string; title: string; about: string; age: string; open: string };

export type Today = { jobs: number; crews: number; mine: MyJob[]; due: Due[]; waiting: Ask[] };

export const quiet: Today = { jobs: 0, crews: 0, mine: [], due: [], waiting: [] };

const tile = (label: string, value: number, tone?: Tile["tone"]): Tile => ({ label, value, ...(value && tone ? { tone } : {}) });

const mine = (j: MyJob): Block => ({
  type: "row",
  id: `j${j.job}`,
  title: j.title,
  subtitle: `${j.project} · ${j.crew}`,
  value: j.at,
  badge: j.onSite ? { text: "on site", tone: "working" } : { text: "planned", tone: "info" },
  tap: { open: `/jobs/${j.job}` },
});

const due = (d: Due, i: number): Block => ({
  type: "row",
  id: `d${i + 1}`,
  title: d.title,
  subtitle: d.crew,
  value: d.by,
  badge: d.late ? { text: "late", tone: "warn" } : { text: "due", tone: "info" },
  tap: { open: `/reports/new?job=${d.job}` },
  accessory: "chevron",
});

const ask = (a: Ask): Block => ({ type: "row", id: a.id, title: a.title, subtitle: a.about, value: a.age, tap: { open: a.open } });

const start: Block = {
  type: "card",
  id: "start",
  title: "Set up your organisation",
  subtitle: "Add sites, people and crews, then plan the first job.",
  buttons: [{ type: "button", id: "open-setup", label: "Open setup", action: "open-setup", style: "primary" }],
};

export const today = (t: Today, fresh: boolean, fill: Fill): Page => ({
  ...(fresh ? {} : { actions: [{ action: "new-report", label: "Write a report" }] }),
  blocks: [
    {
      type: "stat",
      id: "figures",
      items: [tile("jobs today", t.jobs), tile("crews out", t.crews), tile("reports due", t.due.length, "warn"), tile("waiting on you", t.waiting.length, "needs")],
    },
    listed("mine", "My jobs today", t.mine.map(mine), "No job is planned for you today."),
    listed("due", "Reports due", t.due.map(due), "No daily report is due."),
    ...fill("pack-today"),
    listed("waiting", "Waiting on you", t.waiting.map(ask), "Nothing waits for your approval.", true),
    ...(fresh ? [start] : []),
  ],
});

export const screen: Entry<Today> = {
  none: quiet,
  page: (t, at) => today(t, at.shell.org === null, at.fill),
  act: (a) => (a.action === "open-setup" ? { open: "/setup" } : undefined),
};
