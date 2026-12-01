import type { Block, Row, Tone } from "@jirathip-dev/blocks";
import type { Page, Screen } from "./shell.ts";

/// Which projects the table lists.
export type Which = "active" | "planned" | "done" | "all";

/// One line of the projects table; dates are ISO days.
export type ProjectLine = { id: string; name: string; client: string; sites: number; open: number; status: { text: string; tone: Tone }; start: string; end: string };

/// One site of the picked project, with its job count.
export type SiteLine = { id: string; name: string; address: string; jobs: number };

/// What the projects screen shows: the filter, the lines and the picked project's sites with its done share in percent.
export type Projects = { which: Which; projects: ProjectLine[]; picked?: { id: string; done: number; sites: SiteLine[] } };

const which = [
  { value: "active", label: "Active" },
  { value: "planned", label: "Planned" },
  { value: "done", label: "Done" },
  { value: "all", label: "All" },
];

const columns = [
  { id: "name", label: "Project", kind: "text", phone: "title", width: 22 },
  { id: "client", label: "Client", kind: "text", phone: "meta" },
  { id: "sites", label: "Sites", kind: "number", digits: 0, phone: "hide" },
  { id: "open", label: "Open jobs", kind: "number", digits: 0, phone: "value" },
  { id: "status", label: "Status", kind: "tone", phone: "tag" },
  { id: "start", label: "Start", kind: "date", phone: "hide" },
  { id: "end", label: "End", kind: "date", phone: "hide" },
] as const;

const jobs = (n: number) => `${n} job${n === 1 ? "" : "s"}`;

const site = (s: SiteLine): Row => ({ id: s.id, title: s.name, subtitle: s.address, value: jobs(s.jobs), tap: { open: `/sites/${s.id}` }, accessory: "chevron" });

const table = (lines: ProjectLine[]): Block => ({
  type: "table",
  id: "projects",
  title: "Projects",
  columns: [...columns],
  rows: lines.map(({ id, ...cells }) => ({ id, cells, tap: { open: `/projects/${id}` } })),
  filter: true,
  ...(lines.length ? { sort: { by: "start", dir: "asc" }, export: ["csv"] } : { empty: "No projects yet. A project groups the sites and jobs of one piece of work." }),
});

const newSite: Block = { type: "button", id: "new-site", label: "New site", action: "new-site" };

const sites = (view: Projects, pack: Block[]): Block => {
  const line = view.projects.find((p) => p.id === view.picked?.id);
  if (!view.picked || !line) {
    const none: Block[] = [{ type: "list", id: "site-rows", rows: [] }, { type: "text", id: "sites-none", markdown: "Pick a project to see its sites." }, newSite];
    return { type: "section", id: "sites", header: "Sites", blocks: none, side: true };
  }
  const figures: Block = {
    type: "stat",
    id: `${line.id}-figures`,
    items: [
      { label: "sites", value: view.picked.sites.length },
      { label: "open jobs", value: line.open },
      { label: "done", value: `${view.picked.done}%` },
    ],
  };
  const rows: Block = { type: "list", id: "site-rows", rows: view.picked.sites.map((s) => ({ type: "row", ...site(s) })) };
  return { type: "section", id: "sites", header: line.name, blocks: [figures, rows, newSite, ...pack], side: true };
};

const page = (view: Projects, pack: Block[]): Page => ({
  actions: [{ action: "new-project", label: "New project" }],
  blocks: [{ type: "chips", id: "which", name: "which", action: "which", options: which, selected: [view.which] }, table(view.projects), sites(view, pack)],
});

const none: Projects = { which: "active", projects: [] };

/// The default Projects and sites screen: the table, its filter and the picked project's sites, empty with no reader.
export const projects =
  (read?: (picked: string | null) => Projects | Promise<Projects>): Screen =>
  async (fill, picked) =>
    page(read ? await read(picked) : none, fill("pack-site"));
