import type { Block } from "@jirathip-dev/blocks";
import type { Screen } from "./shell.ts";

export type Team = { id: string; name: string; lead: string; people: number; where: string; out: boolean };

export type Thing = { tag: string; name: string; kind: string; where: string; status: "on site" | "free" | "out of service"; next?: string };

export type Person = { id: string; name: string; role: string; team?: string };

export type Crews = { teams: Team[]; things: Thing[]; people: Person[] };

const tones = { "on site": "working", free: "ok", "out of service": "bad" } as const;

const columns = [
  { id: "item", label: "Item", kind: "text", phone: "title" },
  { id: "kind", label: "Kind", kind: "text", phone: "meta" },
  { id: "where", label: "Where", kind: "text", phone: "value" },
  { id: "status", label: "Status", kind: "tone", phone: "tag" },
  { id: "next", label: "Next booked", kind: "date", phone: "hide" },
] as const;

const team = (t: Team) => ({
  type: "row" as const,
  id: t.id,
  title: t.name,
  subtitle: `Lead ${t.lead} · ${t.people} ${t.people === 1 ? "person" : "people"}`,
  value: t.where,
  badge: t.out ? { text: "on site", tone: "working" as const } : { text: "free", tone: "mute" as const },
  tap: { open: `/crews/${t.id}` },
});

const thing = (t: Thing) => ({
  id: t.tag,
  cells: { item: t.name, kind: t.kind, where: t.where, status: { text: t.status, tone: tones[t.status] }, ...(t.next ? { next: t.next } : {}) },
  tap: { open: `/equipment/${t.tag}` },
});

const person = (p: Person) => ({ type: "row" as const, id: p.id, title: p.name, subtitle: p.team ? `${p.role} · ${p.team}` : p.role });

const none: Crews = { teams: [], things: [], people: [] };

export const crew =
  (load: () => Crews | Promise<Crews> = () => none): Screen =>
  async (fill) => {
    const { teams, things, people } = await load();
    const blocks: Block[] = [
      {
        type: "section",
        id: "crews",
        header: "Crews",
        blocks: [
          { type: "list", id: "crew-rows", rows: teams.map(team) },
          ...(teams.length
            ? []
            : [
                { type: "text", id: "crews-none", markdown: "No crews yet. A crew is the people who go out together." } as const,
                { type: "button", id: "new-crew", label: "New crew", action: "new-crew", style: "primary" } as const,
              ]),
        ],
      },
      {
        type: "table",
        id: "equipment",
        title: "Equipment",
        columns: [...columns],
        rows: things.map(thing),
        ...(things.length ? { filter: true } : { empty: "No equipment yet. Add what you book onto jobs." }),
      },
      {
        type: "section",
        id: "people",
        header: "People",
        blocks: [
          { type: "list", id: "people-rows", rows: people.map(person) },
          ...(people.length ? [] : [{ type: "text", id: "people-none", markdown: "No one is invited yet." } as const]),
          { type: "button", id: "invite", label: "Invite people", action: "invite" },
          ...fill("pack-crew"),
        ],
        side: true,
      },
    ];
    return { actions: [{ action: "import", label: "Import" }], blocks };
  };
