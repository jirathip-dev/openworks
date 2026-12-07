import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { openworks, theme } from "../../web/src/index.ts";

const here = dirname(fileURLToPath(import.meta.url));
const { OPENWORKS_URL: url, BLOCKS: blocks } = process.env;
if (!url || !blocks) {
  process.stderr.write("usage: OPENWORKS_URL=<a DEMO_MODE=1 server> BLOCKS=<a blocks checkout with web/node_modules> node crates/openworks-site/shots.mjs\n");
  process.exit(2);
}

const post = async (path, body, token) => {
  const r = await fetch(`${url}${path}`, { method: "POST", headers: token ? { authorization: `Bearer ${token}` } : {}, body });
  if (!r.ok) throw new Error(`${path}: ${r.status} ${await r.text()}`);
  return r.json();
};

const { token } = await post("/auth/demo", JSON.stringify({ email: "shots@example.com" }));
const read = (path, body = "") => post(path, body, token);
const day = (offset) => new Date(Date.now() + offset * 86400000).toISOString().slice(0, 10);
const [teams, workers, projects, clients, jobs] = await Promise.all([
  read("/teams/list"),
  read("/workers/list"),
  read("/projects/list"),
  read("/clients/list"),
  read("/jobs/board", `${day(-180)}\n${day(180)}`),
]);

const stages = { lead: "mute", quoted: "info", won: "ok", done: "mute", lost: "bad" };
const span = (p, edge, pick) => jobs.filter((j) => j.project_id === p.id).map((j) => j[edge]).sort().at(pick) ?? "";
const lines = projects.map((p) => ({
  id: p.id,
  name: p.name,
  client: clients.find((c) => c.id === p.client_id)?.name ?? "",
  sites: p.site_id ? 1 : 0,
  open: jobs.filter((j) => j.project_id === p.id && j.status === "open").length,
  status: { text: p.stage, tone: stages[p.stage] ?? "mute" },
  start: span(p, "planned_start", 0),
  end: span(p, "planned_end", -1),
}));
const crew = (t) => workers.filter((w) => w.team_id === t.id);
const crews = {
  teams: teams.map((t) => ({ id: t.id, name: t.name, lead: crew(t).find((w) => w.title === "Foreman")?.name ?? "", people: crew(t).length, where: "", out: false })),
  things: [],
  people: workers.map((w) => ({ id: w.id, name: w.name, role: w.title, team: teams.find((t) => t.id === w.team_id)?.name })),
};

const app = openworks({
  shell: () => ({ org: "Sample Builders Co., Ltd.", waiting: 0 }),
  read: { projects: () => ({ which: "all", projects: lines }), crew: () => crews },
});
const out = mkdtempSync(join(tmpdir(), "ow-hero-"));
const css = join(out, "openworks.css");
writeFileSync(css, theme());
const runs = [];
for (const name of ["projects", "crew"]) {
  const screen = join(out, `${name}.json`);
  writeFileSync(screen, JSON.stringify(await app.screen(`/${name}`)));
  runs.push({ name, screen, size: "1440x900", css: [css], scripts: [], kinds: [], steps: [], scheme: "light" });
}
writeFileSync(join(out, "plan.json"), JSON.stringify({ out, runs }));
execFileSync("node", ["--no-warnings", join(blocks, "web/shot/cli.ts"), "--plan", join(out, "plan.json")], { stdio: "inherit" });
for (const { name } of runs) copyFileSync(join(out, name, `${name}.png`), join(here, "shots", `${name}.png`));
rmSync(out, { recursive: true, force: true });
process.stdout.write(`${runs.length} shots in crates/openworks-site/shots/\n`);
