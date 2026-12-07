# Shapes

Sketches of the shape, not the final spelling. Why: [`adr.md`](adr.md). How it reads: [`README.md`](README.md).

## Tables (migrations/0020_inspections.sql)

```sql
create table if not exists works.inspection_templates (
    org_id text not null references works.orgs (org_id),
    template_id text not null,
    name text not null,
    version bigint not null check (version > 0),
    items text not null,
    primary key (org_id, template_id)
);

create table if not exists works.inspections (
    org_id text not null references works.orgs (org_id),
    inspection_id text not null,
    number text not null,
    site_id text,
    job_id text,
    template_key text not null,
    template_name text not null,
    template_version bigint not null,
    inspector text not null,
    status text not null check (status in ('started', 'finished')),
    started_at bigint not null,
    finished_at bigint,
    signature text,
    version bigint not null check (version > 0),
    primary key (org_id, inspection_id),
    unique (org_id, number),
    check ((site_id is null) <> (job_id is null)),
    check ((status = 'finished') = (signature is not null)),
    check ((status = 'finished') = (finished_at is not null)),
    foreign key (org_id, site_id) references works.sites (org_id, site_id),
    foreign key (org_id, job_id) references works.jobs (org_id, job_id),
    foreign key (org_id, signature) references works.attachments (org_id, attachment_id)
);

create table if not exists works.inspection_items (
    org_id text not null references works.orgs (org_id),
    inspection_id text not null,
    item_key text not null,
    line bigint not null check (line > 0),
    kind text not null,
    label text not null,
    guidance text not null default '',
    answer text not null default '',
    note text not null default '',
    flag text not null default '',
    answered_at bigint,
    primary key (org_id, inspection_id, item_key),
    unique (org_id, inspection_id, line),
    foreign key (org_id, inspection_id) references works.inspections (org_id, inspection_id)
);

create table if not exists works.inspection_photos (
    org_id text not null references works.orgs (org_id),
    attachment_id text not null,
    inspection_id text not null,
    item_key text not null,
    primary key (org_id, attachment_id),
    foreign key (org_id, attachment_id) references works.attachments (org_id, attachment_id),
    foreign key (org_id, inspection_id, item_key) references works.inspection_items (org_id, inspection_id, item_key)
)
```

- `inspection_templates.items` is the item lines as text, `key⇥kind⇥label⇥guidance` a line each, as `plan_templates.plan` holds task lines. A template is read whole, written whole and copied at start.
- `inspections.template_key` is the org template's id or a pack checklist's key (`example.handover`); with the name and version it says what the inspection was started from. It is not a foreign key: the items were copied.
- An inspection is on a site or on a job, never both, never neither.
- One row per item holds its answer: an item has one answer or none. `answer` is the choice, the decimal as typed, or the text; a photo item leaves it empty.
- The number comes from a series, `INS-{period}-{n}` by year, taken at start as a daily report takes its number.

## Core types

crates/openworks-core/src/inspection.rs, new and collected, so each `pub` item is public API.

```rust
pub enum InspectionStatus { Started, Finished }
pub enum InspectionStep { Answer, Finish }

impl InspectionStatus {
    /// Started takes an answer and stays, or finishes; finished takes neither.
    pub const fn after(self, step: InspectionStep) -> Option<Self>;
    /// Only a started inspection may be discarded.
    pub const fn discards(self) -> bool;
}

/// What an answer to an item of a kind looks like; a screen draws an item from this alone.
pub enum Takes { Choice(&'static [&'static str]), Number, Text, Photo }

pub struct ItemKind { pub key: &'static str, pub takes: Takes }

pub const KINDS: [ItemKind; 4] = [
    ItemKind { key: "pass_fail", takes: Takes::Choice(&["pass", "fail", "na"]) },
    ItemKind { key: "number", takes: Takes::Number },
    ItemKind { key: "text", takes: Takes::Text },
    ItemKind { key: "photo", takes: Takes::Photo },
];

pub enum Answer<'a> { None, Choice(&'a str), Number(f64), Text(&'a str) }

impl Takes {
    /// Reads an answer: a choice is one of the options, a number a plain decimal, a photo item takes none; else why not.
    pub fn read<'a>(&self, text: &'a str) -> Result<Answer<'a>, String>;
    /// Whether an item is answered: a photo item by a photo, any other by its answer.
    pub fn answered(&self, answer: &str, photos: i64) -> bool;
}

pub struct Item { pub key: &'static str, pub kind: &'static str, pub label: &'static str, pub guidance: &'static str }
pub struct Checklist { pub key: &'static str, pub name: &'static str, pub version: i64, pub items: &'static [Item] }

/// One answer as a check sees it.
pub struct Answered<'a> {
    pub checklist: &'a str,
    pub item: &'a str,
    pub kind: &'a str,
    pub answer: Answer<'a>,
    pub note: &'a str,
}

pub enum Finding { Fine, Flagged(String), Refused(String) }
pub type Check = fn(&Answered) -> Finding;

/// What a pack adds to inspections.
#[derive(Default)]
pub struct Inspecting { pub kinds: Vec<ItemKind>, pub checklists: Vec<Checklist>, pub checks: Vec<Check> }

impl Inspecting {
    /// The kind with this key: the core's four, then the packs'.
    pub fn kind(&self, key: &str) -> Option<&ItemKind>;
    pub fn checklist(&self, key: &str) -> Option<&Checklist>;
    /// Runs every check in the order added: the first refusal, else the flags, a line each; empty is fine.
    pub fn check(&self, answered: &Answered) -> Result<String, String>;
}

/// The fields a print template for `inspections` may name.
pub const INSPECTION_REPORT: &[(&str, Shape)] = &[…];
```

crates/openworks-core/src/print.rs, new:

```rust
/// What a field of a print's data is.
pub enum Shape { Text, Image, List(&'static [(&'static str, Shape)]) }
```

Changed, by one line each:

```rust
pub struct Pack { …, pub inspecting: Inspecting }                                       // pack.rs
pub struct Call<'a> { …, pub inspecting: &'a Inspecting, pub prints: &'a [Print] }      // declaration.rs
pub enum Refused { …, DuplicateKey(String) }                                            // router.rs
```

`build()` refuses a pack kind or checklist whose key the core or another pack holds. Every change adds; no public item of 0.2.0 is dropped or changed, so the surface gate passes without a breaking version.

## Operations

`/inspection-templates`, key `inspection_templates`:

| Operation | Declared | Needs | Body | Answers |
|---|---|---|---|---|
| `list` | read | Read | none | a JSON page of `inspection_templates`: `name`, `version`, `origin` (`org` or `pack`), `items`; the org's, then the packs' |
| `save` | create | Settings | `id` (empty adds one), `name`, then an item line each | its id; the version goes up by one; refused for a key a pack holds, a kind nobody holds, a key used twice |

`/inspections`, key `inspections`:

| Operation | Declared | Needs | Body | Answers |
|---|---|---|---|---|
| `start` | create | Write | `site` or `job`, its id, the template's id or a pack checklist's key | its id; the caller is the inspector |
| `list` | list | Read | `site` or `job`, its id | records of kind `inspections` |
| `get` | list | Read | id | one record of kind `inspections` |
| `items` | list | Read | id | records of kind `inspection_items`: `line`, `kind`, `label`, `guidance`, `answer`, `note`, `flag`, `photos` (how many) |
| `answer` | write | Write | id, item key, answer, note | the flag, empty when fine; 400 with the pack's message when refused |
| `photos` | list | Read | id | records of kind `inspection_photos`: `item_key`, `name`, `size`; never the content |
| `photo-add` | create, by hand | Write | id, item key, name, then the content | the file's id |
| `finish` | write, by hand | Write | id, signature file id | its id; refused naming the first item not answered |
| `discard` | write, by hand | Write | id | its id |
| `print` | read | Read | id, then optionally a pack print's key | the report as text |
| `report` | write, by hand | Read | id, then optionally a pack print's key | the PDF's file key; a finished inspection only (slice 6) |

- Reach: a role that holds the word for every record reaches every inspection; one that holds it for its own reaches those it is the inspector of. One predicate, `($3::text is null or inspector = $3)`, on every read and write. `start` on a job also needs the job, through `crate::jobs::job`.
- `finish` is its inspector's alone, whatever the role: the signature is theirs.
- The three list reads carry `ext`, so a pack extends `inspections`, `inspection_items` and `inspection_photos` as it extends any record. `inspection-templates/list` is a plain read that answers the same JSON without `ext`: a list read's body cannot see the packs' checklists.
- An assistant may propose `start` and `answer`; a file, a signature and a delete stay by hand.
- `report` is declared a write so that taking the signed report leaves an audit row and an event; it needs only Read.
- A photo is stored through `crate::files::store` under the tag `inspections/<id>`, as a daily report's is.

## The report's data shape

Declared once as `INSPECTION_REPORT`; contract/prints/inspection_report.json is the same shape as JSON, text as `{"type":"string"}`, an image as `{"type":"string","format":"image"}`, a list as an array of objects.

| Field | What |
|---|---|
| `number`, `status` | the inspection's |
| `template`, `template_version` | the name and version it was started from |
| `site`, `address` | the site's, through the job's project when it is on a job; empty when that project has none |
| `job` | the job's number; empty on a site |
| `inspector` | the member's email |
| `started` | when, as text |
| `flagged` | how many items carry a flag |
| `items[]` | `line`, `label`, `guidance`, `kind`, `answer`, `notes[]` (`note`), `flags[]` (`flag`), `photos[]` (`photo`, an image) |
| `signed[]` | none, or one: `at`, `signature` (an image) |

A list of none or one is how a template prints a line only when there is something to print, as the daily report's `voided` does. An image prints as its file name in text and as the picture in the PDF.

templates/inspection_report.txt:

```text
Inspection {{number}}
{{template}}, version {{template_version}}
{{site}} {{address}} {{job}}
Inspector: {{inspector}}
{{status}}, started {{started}}
Flagged: {{flagged}}

{{#items}}{{line}}. {{label}}: {{answer}}
{{#notes}}   Note: {{note}}
{{/notes}}{{#flags}}   Flagged: {{flag}}
{{/flags}}{{#photos}}   Photo: {{photo}}
{{/photos}}{{/items}}
{{#signed}}Signed {{at}}: {{signature}}
{{/signed}}
```

## The print renderer

crates/openworks/src/router/print.rs takes `Field`, `Fields`, `items` and `render` from `areas/reports.rs`, which then calls it. It gains the image field and one guard.

```rust
pub(crate) enum Field { Text(String), Image { file: String, name: String }, List(Vec<Fields>) }
pub(crate) type Fields = Vec<(&'static str, Field)>;

/// Prints the template over the fields as text; an image prints as its name.
pub(crate) fn text(template: &str, fields: &Fields) -> Result<String, Fail>;
/// Fails when the fields hold a name the shape does not.
pub(crate) fn fits(shape: &[(&str, Shape)], fields: &Fields) -> Result<(), Fail>;
```

Slice 6 adds the one call the PDF needs, with whatever signature the shared pipeline gives it: the same template and fields, plus the org's letterhead and the host's files.
