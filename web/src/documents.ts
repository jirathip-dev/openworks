import type { Action, Answer, Block, TableRow, Tone } from "@jirathip-dev/blocks";

type Day = string;

type Standing = "valid" | "during" | "before" | "expired";

type Numbered = { number?: string; issued?: Day; link?: string };

type Version = Numbered & { id: string; file: string; added: Day; expires?: Day; replacedBy: string; replacedAt: Day };

type Held = Numbered & { id: string; type: string; file: string; standing: Standing; added: Day; expires?: Day; earlier: Version[] };

type Needed = { key: string; type: string; held: Held | null };

type Chip = "valid" | "expiring" | "not_valid";

type Checked = { job: string; start: Day; end: Day; zone: string };

/// A company document type: its key, its name as written, and whether it is retired.
export type DocumentType = { key: string; name: string; retired: boolean };

/// A job's required types and what the box offers: an empty `title` is every seat; the box names its chips `every` and `title:<title>`.
export type Required = { write: boolean; titles: string[]; types: DocumentType[]; needs: { title: string; type: string }[] };

export type SeatDocuments = { seat: string; title: string; worker: string; name: string; chip: Chip; needed: Needed[]; other: Held[]; write: boolean };

type Reason = { type: string; standing: Exclude<Standing, "valid"> | "missing"; expires?: Day };

type Candidate = { worker: string; name: string; crew: string | null; chip: Chip; reasons: Reason[]; booked?: { title: string; start: Day; end: Day } };

export type OpenSeat = { seat: string; title: string; needs: string[]; candidates: Candidate[] };

export type Requirements = { seated: number; notValid: number; expiring: number };

const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const weekdays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const parts = (d: Day) => {
  const [y = 0, m = 1, n = 1] = d.split("-").map(Number);
  return { y, m, n };
};
const day = (d: Day, year: number) => {
  const { y, m, n } = parts(d);
  return `${weekdays[new Date(Date.UTC(y, m - 1, n)).getUTCDay()]} ${n} ${months[m - 1]}${y === year ? "" : ` ${y}`}`;
};

const jobDays = (start: Day, end: Day) => {
  const year = parts(start).y;
  return start === end ? day(start, year) : `${day(start, year)} to ${day(end, year)}`;
};

const chips: Record<Chip, { text: string; tone: Tone }> = {
  valid: { text: "✓ valid", tone: "ok" },
  expiring: { text: "⚠ expires during job", tone: "warn" },
  not_valid: { text: "✕ not valid", tone: "bad" },
};

const judged: Record<Standing | "missing", Chip> = { valid: "valid", during: "expiring", before: "not_valid", expired: "not_valid", missing: "not_valid" };

const badge = (s: Standing | "missing") => chips[judged[s]];

const until: Record<Standing, (d: Day, year: number) => string> = {
  valid: (d, y) => `expires ${day(d, y)}`,
  during: (d, y) => `expires ${day(d, y)}, during the job`,
  before: (d, y) => `expires ${day(d, y)}, before the job starts`,
  expired: (d, y) => `expired ${day(d, y)}`,
};

const sheet = (s: SeatDocuments) => `documents-${s.worker}`;

const button = (id: string, label: string, action: string, values: Record<string, string>, primary = false): Block => ({
  type: "button",
  id,
  label,
  action,
  values,
  ...(primary ? { style: "primary" as const } : {}),
});

const view = (d: Version | Held): Block => (d.link ? { type: "button", id: `view-${d.id}`, label: "View", tap: { url: d.link } } : button(`view-${d.id}`, "View", "document-view", { document: d.id }));

const masked = (n: string) => {
  const chars = [...n];
  return `••••${chars.length > 4 ? chars.slice(-4).join("") : ""}`;
};

const file = (d: Version | Held, y: number) => [d.link ? "linked file" : d.file, ...(d.number ? [`No. ${masked(d.number)}`] : []), ...(d.issued ? [`issued ${day(d.issued, y)}`] : [])].join(" · ");

const line = (h: Held, y: number) => `${file(h, y)} · added ${day(h.added, y)} · ${h.expires ? until[h.standing](h.expires, y) : "no expiry"}`;

const subtitle = (h: Held, y: number) => (h.standing === "valid" ? line(h, y) : { text: line(h, y), tone: badge(h.standing).tone });

const earlier = (h: Held, y: number): Block => ({
  type: "card",
  id: `earlier-${h.id}`,
  fold: { line: `Earlier versions (${h.earlier.length})` },
  blocks: h.earlier.map((v) => ({
    type: "card",
    id: `version-${v.id}`,
    title: `Replaced by ${v.replacedBy}, ${day(v.replacedAt, y)}`,
    subtitle: `${file(v, y)} · added ${day(v.added, y)} · ${v.expires ? `expired ${day(v.expires, y)}` : "no expiry"}`,
    buttons: [view(v)],
  })),
});

const acted = (h: Held | null, buttons: Block[], y: number) => {
  if (h?.earlier.length) return { blocks: [{ type: "card" as const, id: `acts-${h.id}`, buttons }, earlier(h, y)] };
  return buttons.length ? { buttons } : {};
};

const writes = (s: SeatDocuments, n: Needed): Block[] => {
  if (!s.write) return [];
  const h = n.held;
  if (!h) return [button(`upload-${n.key}`, "Upload", "document-upload", { worker: s.worker, type: n.key }, true)];
  return [button(`replace-${h.id}`, "Replace", "document-replace", { document: h.id }, badge(h.standing).tone === "bad")];
};

const required = (s: SeatDocuments, n: Needed, y: number): Block => {
  const h = n.held;
  const buttons = [...(h ? [view(h)] : []), ...writes(s, n)];
  const none = s.write ? "None held." : "None held. Someone with the documents right can upload it.";
  return { type: "card", id: `need-${n.key}`, title: n.type, badge: badge(h ? h.standing : "missing"), subtitle: h ? subtitle(h, y) : { text: none, tone: "bad" }, ...acted(h, buttons, y) };
};

const other = (h: Held, y: number): Block => ({ type: "card", id: `other-${h.id}`, title: h.type, badge: badge(h.standing), subtitle: subtitle(h, y), ...acted(h, [view(h)], y) });

const said = (n: Needed, y: number) => {
  const h = n.held;
  if (!h) return `${n.type} none held`;
  return `${n.type} ${until[h.standing](h.expires ?? "", y)}`;
};

const verdict = (s: SeatDocuments, y: number) => {
  const of = (n: Needed) => judged[n.held ? n.held.standing : "missing"];
  const bad = s.needed.filter((n) => of(n) === "not_valid");
  const warn = s.needed.filter((n) => of(n) === "expiring");
  if (s.chip === "not_valid") return `Not valid: ${[...bad, ...warn].map((n) => said(n, y)).join("; ")}.`;
  if (s.chip === "expiring") return `Expires during the job: ${warn.map((n) => `${n.type} on ${day(n.held?.expires ?? "", y)}`).join("; ")}.`;
  return "Valid: every document this seat needs runs past the job's last day.";
};

/// The line under the crew documents PDF button: what the file holds, then each person's documents that are missing or do not run through the job.
export const contents = (seats: SeatDocuments[], start: Day): string => {
  const y = parts(start).y;
  const flagged = seats.flatMap((s) => {
    const off = s.needed.filter((n) => n.held?.standing !== "valid");
    return off.length ? [`${s.name}: ${off.map((n) => (n.held ? said(n, y) : `${n.type} missing`)).join("; ")}.`] : [];
  });
  return ["One file for the client: a cover, then each person's divider and documents.", ...flagged, ...(flagged.length ? ["The PDF says so."] : [])].join(" ");
};

/// A seat's row: the person, the seat's title and the document chip, which opens the popover.
export const chip = (s: SeatDocuments): Block => ({ type: "row", id: s.seat, title: s.name, subtitle: s.title, badge: chips[s.chip], tap: { sheet: sheet(s) }, accessory: "chevron" });

/// The seat's documents: the types it needs first, each with View and Replace or Upload when the caller may write, then the person's other documents, View only.
export const popover = (s: SeatDocuments, c: Checked): Block => {
  const y = parts(c.start).y;
  return {
    type: "modal",
    id: sheet(s),
    title: `${s.name} · documents`,
    message: `${s.title} on ${c.job}. ${verdict(s, y)} Checked against the job's days, ${jobDays(c.start, c.end)}, UTC${c.zone}.`,
    blocks: [
      { type: "text", id: "required-head", markdown: `**Required for this seat (${s.needed.length})**` },
      ...s.needed.map((n) => required(s, n, y)),
      { type: "text", id: "other-head", markdown: `**Other documents (${s.other.length})**` },
      ...s.other.map((h) => other(h, y)),
    ],
    cancel: "Close",
  };
};

const of = (r: Required, title: string) => r.needs.filter((n) => n.title === title).map((n) => n.type);

const named = (r: Required, keys: string[]) => keys.map((k) => r.types.find((t) => t.key === k)?.name ?? k).join(", ");

const titled = (r: Required) => [...new Set([...r.titles, ...r.needs.map((n) => n.title).filter(Boolean)])];

const ON_TOP = "on top of every seat's";

/// The job panel's Required documents: what every seat needs, each seat title's types on top, the rest folded into one line.
export const requiredSection = (r: Required): Block => {
  const titles = titled(r);
  const own = titles.filter((t) => of(r, t).length);
  const bare = titles.filter((t) => !of(r, t).length);
  const any = r.needs.length > 0;
  const every = of(r, "");
  return {
    type: "section",
    id: "required",
    header: "Required documents",
    blocks: [
      ...(any
        ? [
            {
              type: "list" as const,
              id: "required-rows",
              rows: [
                { type: "row" as const, id: "req-all", title: "Every seat", value: every.length ? named(r, every) : "nothing" },
                ...own.map((t) => ({ type: "row" as const, id: `req-${t}`, title: t, subtitle: ON_TOP, value: named(r, of(r, t)) })),
                ...(bare.length ? [{ type: "row" as const, id: "req-bare", title: bare.join(", "), value: "nothing more" }] : []),
              ],
            },
            { type: "text" as const, id: "required-note", markdown: "A seat needs every seat's types and its own title's. The chips below judge each seat on them." },
          ]
        : [{ type: "text" as const, id: "required-none", markdown: "This job requires no documents, so every seat reads valid. Set some to have the crew's papers checked against the job's days." }]),
      ...(r.write ? [{ type: "button" as const, id: "required-edit", label: "Set required documents", tap: { sheet: "required-box" }, ...(any ? {} : { style: "primary" as const }) }] : []),
    ],
  };
};

const slug = (title: string) => title.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-");

const choose = (r: Required, title: string, offered: string[]): Block[] => {
  const picked = of(r, title);
  const shown = r.types.filter((t) => (t.retired ? picked.includes(t.key) : offered.includes(t.key) || picked.includes(t.key)));
  const id = title ? `title-${slug(title)}` : "every";
  return [
    { type: "text", id: `${id}-head`, markdown: title ? `**${title}** · ${ON_TOP}` : "**Every seat**" },
    {
      type: "chips",
      id,
      name: title ? `title:${title}` : "every",
      multi: true,
      options: shown.map((t) => {
        const name = t.retired ? `${t.name} (retired)` : t.name;
        return { value: t.key, label: picked.includes(t.key) ? `✓ ${name}` : name };
      }),
      selected: picked,
    },
  ];
};

/// The box that sets a job's required types: every seat's chips, then each seat title's, those needing nothing more folded; Save sends `require` with the job's id.
export const requiredBox = (job: { id: string; title: string }, r: Required): Block => {
  const live = r.types.filter((t) => !t.retired).map((t) => t.key);
  const every = of(r, "");
  const beyond = live.filter((k) => !every.includes(k));
  const titles = titled(r);
  const bare = titles.filter((t) => !of(r, t).length);
  return {
    type: "modal",
    id: "required-box",
    title: `Required documents · ${job.title}`,
    message: "Pick the types every seat needs, then what a seat title needs on top. Saving replaces the job's whole set. It never stops anyone being assigned.",
    blocks: [
      ...choose(r, "", live),
      ...titles.filter((t) => of(r, t).length).flatMap((t) => choose(r, t, beyond)),
      ...(bare.length ? [{ type: "card" as const, id: "bare-titles", fold: { line: `${bare.join(", ")} · nothing more` }, blocks: bare.flatMap((t) => choose(r, t, beyond)) }] : []),
    ],
    ok: "Save",
    done: { label: "Save", action: "require", values: { job: job.id } },
    cancel: "Cancel",
  };
};

const a = (title: string) => `${/^[aeiou]/i.test(title) ? "an" : "a"} ${title}`;

const worst: Record<Reason["standing"], number> = { missing: 0, expired: 1, before: 2, during: 3 };

const told: Record<Reason["standing"], { text: string; tone: Tone }> = {
  missing: { text: "✕ Missing", tone: "bad" },
  expired: { text: "✕ Expired", tone: "bad" },
  before: { text: "✕ Before job", tone: "bad" },
  during: { text: "⚠ During job", tone: "warn" },
};

const order: Record<Chip, number> = { valid: 0, expiring: 1, not_valid: 2 };

const why = (s: OpenSeat, c: Candidate, y: number): Block => ({
  type: "modal",
  id: `why-${s.seat}-${c.worker}`,
  title: c.name,
  blocks: [
    {
      type: "list",
      id: `why-rows-${s.seat}-${c.worker}`,
      rows: [
        ...[...c.reasons].sort((x, y) => worst[x.standing] - worst[y.standing]).map((r, i) => ({ type: "row" as const, id: `why-${s.seat}-${c.worker}-${i}`, title: r.type, ...(r.expires ? { value: day(r.expires, y) } : {}), badge: told[r.standing] })),
        ...(c.booked ? [{ type: "row" as const, id: `why-${s.seat}-${c.worker}-booked`, title: c.booked.title, subtitle: jobDays(c.booked.start, c.booked.end), badge: { text: "Booked", tone: "mute" as const } }] : []),
      ],
    },
  ],
  cancel: "Close",
});

const crewOf = (c: Candidate) => c.crew ?? "No crew";

const rows = (s: OpenSeat): TableRow[] =>
  [...new Set(s.candidates.map(crewOf))]
    .sort((x, y) => Number(x === "No crew") - Number(y === "No crew") || x.localeCompare(y))
    .flatMap((crew) => [
      { id: `team-${slug(crew)}`, group: true, cells: { name: crew } },
      ...s.candidates
        .filter((c) => crewOf(c) === crew)
        .sort((x, y) => order[x.chip] - order[y.chip] || Number(!!x.booked) - Number(!!y.booked) || x.name.localeCompare(y.name))
        .map((c) => ({
          id: c.worker,
          cells: { name: c.name, docs: { text: chips[c.chip].text.charAt(0), tone: chips[c.chip].tone }, ...(c.booked ? { booked: { text: "booked", tone: "mute" as const } } : {}) },
          ...(c.chip !== "valid" || c.booked ? { tap: { sheet: `why-${s.seat}-${c.worker}` } } : {}),
        })),
    ]);

/// An open seat's row: tapping it opens the picker of the first open seat with its title.
export const open = (s: OpenSeat, first: OpenSeat): Block => ({ type: "row", id: s.seat, title: "Open seat", subtitle: s.title, value: "Assign", tap: { sheet: `assign-${first.seat}` }, accessory: "chevron" });

const candidates = (s: OpenSeat) => `candidates-${s.seat}`;

/// Whether a job's seat is open.
export const vacant = (s: SeatDocuments | OpenSeat): s is OpenSeat => "candidates" in s;

/// A job's open seats with an open seat's title, in seat order.
export const alike = (seats: (SeatDocuments | OpenSeat)[], s: OpenSeat) => seats.filter((o): o is OpenSeat => vacant(o) && o.title === s.title);

/// A picker's ticks: each person goes to the host as `seat-person` in the title's next open seat; more ticks than open seats seat no one.
export const seatPeople = async (a: Action, seats: (SeatDocuments | OpenSeat)[], host: (a: Action) => Promise<Answer>): Promise<Answer> => {
  const from = seats.find((s): s is OpenSeat => vacant(s) && candidates(s) === a.block);
  const free = from ? alike(seats, from) : [];
  const rows = a.values?.["rows"];
  const workers = Array.isArray(rows) ? rows.map(String) : [];
  if (workers.length > free.length) return { toast: { title: `${free.length} open ${free.length === 1 ? "seat" : "seats"}`, tone: "bad" } };
  let last: Answer = {};
  for (const [i, worker] of workers.entries()) last = await host({ ...a, action: "seat-person", block: `seat-${worker}`, values: { seat: free[i]?.seat, worker } });
  return last;
};

/// Who could fill an open seat's title: a checklist by crew with each person's chip and booking, and a reasons sheet behind each ⚠, ✕ or booking; seating is never blocked.
export const picker = (s: OpenSeat, c: { job: string; start: Day }): Block[] => {
  const head = { type: "modal" as const, id: `assign-${s.seat}`, title: `Seat ${a(s.title)} · ${c.job}`, cancel: "Close" };
  if (!s.candidates.length) return [{ ...head, blocks: [{ type: "text", id: "no-one", markdown: "No one left to seat." }] }];
  const y = parts(c.start).y;
  return [
    {
      ...head,
      blocks: [
        { type: "form", id: "find", fields: [{ type: "search", name: "who", label: "Search", placeholder: "Name or crew", filters: candidates(s) }] },
        {
          type: "table",
          id: candidates(s),
          columns: [
            { id: "name", label: "Name", kind: "text", phone: "title", sort: false },
            { id: "docs", label: "Docs", kind: "tone", phone: "tag", sort: false },
            { id: "booked", label: "Booked", kind: "tone", phone: "tag", sort: false },
          ],
          rows: rows(s),
          filter: false,
          select: { actions: [{ action: "seat-people", label: "Seat" }] },
        },
      ],
    },
    ...s.candidates.filter((p) => p.chip !== "valid" || p.booked).map((p) => why(s, p, y)),
  ];
};

const expire = (n: number) => `${n} ${n === 1 ? "expires" : "expire"} during job`;

/// A job's documents chip: not valid seats first, then those expiring during the job, else all valid; `mixed` adds the expiring count beside the not valid one.
export const requirement = (r: Requirements, mixed = true): { text: string; tone: Tone } => {
  if (!r.seated) return { text: "no one seated", tone: "mute" };
  if (r.notValid) return { text: `✕ ${r.notValid} not valid${mixed && r.expiring ? `, ${expire(r.expiring)}` : ""}`, tone: "bad" };
  if (r.expiring) return { text: `⚠ ${mixed ? expire(r.expiring) : "expires during job"}`, tone: "warn" };
  return { text: "✓ all valid", tone: "ok" };
};

/// The line under a job that says how many seats expire during it, for a badge too short to hold the count.
export const expiring = (r: Requirements) => (r.seated && r.expiring ? ` · ⚠ ${r.expiring} ${r.expiring === 1 ? "seat expires" : "seats expire"} during job` : "");
