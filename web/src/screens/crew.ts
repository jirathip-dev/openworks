import type { Action, Answer, Block } from "@jirathip-dev/blocks";
import type { DocumentType } from "../documents.ts";
import type { Entry } from "../screen.ts";
import type { Fill, Page } from "../shell.ts";

export type Team = { id: string; name: string; lead: string; people: number; where: string; out: boolean };

export type Thing = { tag: string; name: string; kind: string; where: string; status: "on site" | "free" | "out of service"; next?: string };

export type Person = { id: string; name: string; role: string; team?: string };

export type DocumentTypes = { write: boolean; types: DocumentType[] };

export type Crews = { teams: Team[]; things: Thing[]; people: Person[]; documents?: DocumentTypes };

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

const editing = { get: "editing" };

const shown = (t: DocumentType, write: boolean): Block =>
  write
    ? { type: "row", id: `type-${t.key}`, title: t.name, handle: true, accessory: "chevron", tap: { set: [{ key: "editing", to: t.key }] }, show: { not: { eq: [editing, t.key] } } }
    : { type: "row", id: `type-${t.key}`, title: t.name };

const renaming = (t: DocumentType): Block => ({
  type: "card",
  id: `type-${t.key}-edit`,
  show: { eq: [editing, t.key] },
  blocks: [
    { type: "form", id: `type-${t.key}-form`, fields: [{ type: "text", name: `name_${t.key}`, label: "Name", value: t.name }], submit: { label: "Save", action: "type-save", values: { key: t.key } } },
    { type: "text", id: `type-${t.key}-say`, markdown: "A new name shows on every document of this type, the ones already held included." },
  ],
  buttons: [
    { type: "button", id: `retire-${t.key}`, label: "Retire", action: "type-retire", values: { key: t.key } },
    { type: "button", id: `cancel-${t.key}`, label: "Cancel", tap: { set: [{ key: "editing", to: null }] } },
  ],
});

const retiredFold = (retired: DocumentType[], write: boolean): Block => ({
  type: "card",
  id: "retired",
  fold: { line: `Retired (${retired.length})` },
  blocks: retired.map((t) => ({
    type: "card",
    id: `retired-${t.key}`,
    title: t.name,
    subtitle: "Kept on every document already held. Not offered for new documents or jobs.",
    ...(write ? { buttons: [{ type: "button", id: `restore-${t.key}`, label: "Restore", action: "type-restore", values: { key: t.key } }] } : {}),
  })),
});

const adding: Block = { type: "form", id: "type-add", fields: [{ type: "text", name: "name", label: "Add a type", placeholder: "e.g. Scaffold card" }], submit: { label: "Add", action: "type-save" } };

const documentTypes = ({ write, types }: DocumentTypes): Block => {
  const live = types.filter((t) => !t.retired);
  const retired = types.filter((t) => t.retired);
  return {
    type: "section",
    id: "document-types",
    header: "Document types",
    side: true,
    blocks: [
      {
        type: "text",
        id: "types-note",
        markdown: write
          ? "The papers a person can hold: certificates, permits, licences. Drag to set the order the documents box lists them in. Tap one to rename or retire it."
          : "The papers a person can hold. Only an Owner or someone with the documents right can change this list.",
      },
      {
        type: "list",
        id: "type-rows",
        rows: live.flatMap((t) => (write ? [shown(t, true), renaming(t)] : [shown(t, false)])),
        empty: write ? "No document types yet. Add the first below, say First aid or Working at height; then documents can be added to people and jobs can require them." : "No document types yet.",
        ...(write ? { reorder: { action: "type-order", name: "order" } } : {}),
      },
      ...(retired.length ? [retiredFold(retired, write)] : []),
      ...(write ? [adding] : []),
    ],
  };
};

export const crew = ({ teams, things, people, documents }: Crews, fill: Fill): Page => {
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
    ...(documents ? [documentTypes(documents)] : []),
  ];
  return { actions: [{ action: "import", label: "Import" }], blocks, ...(documents?.write ? { state: { editing: null } } : {}) };
};

const retire = async (a: Action, read: (() => Promise<Crews>) | undefined, host: () => Promise<Answer>): Promise<Answer> => {
  const key = String(a.values?.["key"]);
  const name = (await read?.())?.documents?.types.find((t) => t.key === key)?.name;
  const answer = await host();
  if (answer.toast || name === undefined) return answer;
  return { ...answer, toast: { title: `Retired ${name}. It stays on documents already held.`, undo: { label: "Undo", action: "type-restore", values: { key } } } };
};

export const screen: Entry<Crews> = {
  none: { teams: [], things: [], people: [] },
  page: (c, at) => crew(c, at.fill),
  act: (a, _at, read, host) => (a.action === "type-retire" ? retire(a, read, host) : undefined),
};
