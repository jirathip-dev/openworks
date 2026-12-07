import type { Act, Block, Lit, SideLink } from "@jirathip-dev/blocks";

const links = [
  { id: "today", screen: "today", title: "Today", label: "Today", icon: "☀" },
  { id: "planner", screen: "planner", title: "Planner", label: "Planner", icon: "▤" },
  { id: "projects", screen: "projects", title: "Projects and sites", label: "Projects and sites", icon: "◆" },
  { id: "orders", screen: "orders", title: "Job orders", label: "Job orders", icon: "☰" },
  { id: "reports", screen: "report", title: "Daily report", label: "Daily reports", icon: "✎" },
  { id: "requests", screen: "request", title: "Manpower request", label: "Manpower requests", icon: "⊕" },
  { id: "approvals", screen: "approvals", title: "Approvals", label: "Approvals", icon: "✓" },
  { id: "crew", screen: "crew", title: "Crew and equipment", label: "Crew and equipment", icon: "◉" },
] as const;
const foot = { id: "setup", screen: "setup", title: "Setup", label: "Setup", icon: "⚙" } as const;

export const destinations = [...links, foot];

export type Destination = (typeof destinations)[number]["id"];

export type Shell = { org: string | null; waiting: number };

export type SlotName = "pack-today" | "pack-site" | "pack-job" | "pack-crew" | "pack-report" | "pack-order" | "pack-request";

export type Filler = { pack: string; blocks: Block[] };

export type Slots = Partial<Record<SlotName, Filler[]>>;

export type Fill = (slot: SlotName) => Block[];

export type Page = { id?: string; title?: string; actions?: Act[]; state?: Record<string, Lit>; blocks: Block[] };

export type Screen = (fill: Fill, id: string | null) => Page | Promise<Page>;

export const filler =
  (slots: Slots): Fill =>
  (slot) =>
    (slots[slot] ?? []).map((f, i) => ({ type: "section", id: i ? `${slot}-${i + 1}` : slot, header: f.pack, blocks: f.blocks }));

const link = (l: (typeof destinations)[number], current: Destination, badge?: number): SideLink => ({
  label: l.label,
  href: `#${l.id}`,
  icon: l.icon,
  ...(l.id === current ? { current: true } : {}),
  ...(badge ? { badge: { count: badge, tone: "bad" } } : {}),
});

const nav = (current: Destination, shell: Shell): Block => ({
  type: "sidebar",
  id: "nav",
  label: "openworks",
  brand: { label: shell.org ?? "New organisation", href: "#today", icon: "◈" },
  groups: [{ links: links.map((l) => link(l, current, l.id === "approvals" ? shell.waiting : 0)) }],
  footer: [link(foot, current)],
});

export const frame = (at: Destination, shell: Shell, page: Page): Block => {
  const d = destinations.find((l) => l.id === at) ?? foot;
  return {
    type: "screen",
    id: page.id ?? d.screen,
    title: page.title ?? d.title,
    ...(page.actions?.length ? { actions: page.actions } : {}),
    ...(page.state ? { state: page.state } : {}),
    blocks: [nav(at, shell), ...page.blocks],
  };
};

export const listed = (id: string, header: string, rows: Block[], none: string, side = false): Block => ({
  type: "section",
  id,
  header,
  blocks: [{ type: "list", id: `${id}-rows`, rows }, ...(rows.length ? [] : [{ type: "text", id: `${id}-none`, markdown: none } as const])],
  ...(side ? { side } : {}),
});

export const chips = <T extends string>(options: readonly T[], at: T): Block => ({
  type: "chips",
  id: "which",
  name: "which",
  action: "which",
  options: options.map((value) => ({ value, label: value.charAt(0).toUpperCase() + value.slice(1) })),
  selected: [at],
});
