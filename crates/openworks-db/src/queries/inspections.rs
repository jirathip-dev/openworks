/// Lists an org's inspection templates by name: id, name, version and item lines.
pub const TEMPLATES: &str = "select template_id, name, version, items from works.inspection_templates where org_id = $1 order by name, template_id";

/// Reads one inspection template by id: id, name, version and item lines.
pub const TEMPLATE: &str =
    "select template_id, name, version, items from works.inspection_templates where org_id = $1 and template_id = $2";

/// Adds a template at version 1, or overwrites its name and items and raises its version by one; returns its id.
pub const SAVE_TEMPLATE: &str = "insert into works.inspection_templates (org_id, template_id, name, version, items) values ($1, $2, $3, 1, $4) on conflict (org_id, template_id) do update set name = excluded.name, items = excluded.items, version = works.inspection_templates.version + 1 returning template_id";

/// Starts an inspection on a site or a job from a template's key, name and version, by its inspector; returns its id.
pub const START: &str = "insert into works.inspections (org_id, inspection_id, number, site_id, job_id, template_key, template_name, template_version, inspector, status, started_at, version) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'started', $10, 1) returning inspection_id";

/// Copies one item into an inspection: its key, line, kind, label and guidance.
pub const ADD_ITEM: &str = "insert into works.inspection_items (org_id, inspection_id, item_key, line, kind, label, guidance) values ($1, $2, $3, $4, $5, $6, $7)";

/// Reads one inspection the caller reaches (`$3` the inspector, null for any): id, number, site, job, template key, name and version, inspector, status, start and finish times, signature file and version.
pub const GET: &str = "select inspection_id, number, site_id, job_id, template_key, template_name, template_version, inspector, status, started_at, finished_at, signature, version from works.inspections where org_id = $1 and inspection_id = $2 and ($3::text is null or inspector = $3)";

/// Lists the inspections on a site (`$2`) or a job (`$3`) the caller reaches (`$4`), by start, with the columns `GET` reads.
pub const LIST: &str = "select inspection_id, number, site_id, job_id, template_key, template_name, template_version, inspector, status, started_at, finished_at, signature, version from works.inspections where org_id = $1 and site_id is not distinct from $2::text and job_id is not distinct from $3::text and ($4::text is null or inspector = $4) order by started_at, number";

/// Lists an inspection's items by line: key, line, kind, label, guidance, answer, note, flag and how many photos.
pub const ITEMS: &str = "select i.item_key, i.line, i.kind, i.label, i.guidance, i.answer, i.note, i.flag, (select count(*) from works.inspection_photos p where p.org_id = i.org_id and p.inspection_id = i.inspection_id and p.item_key = i.item_key) from works.inspection_items i where i.org_id = $1 and i.inspection_id = $2 order by i.line";

/// Reads one item's kind.
pub const ITEM: &str =
    "select kind from works.inspection_items where org_id = $1 and inspection_id = $2 and item_key = $3";

/// Keeps an item's answer, note and flag and when it was answered; returns its key.
pub const ANSWER: &str = "update works.inspection_items set answer = $4, note = $5, flag = $6, answered_at = $7 where org_id = $1 and inspection_id = $2 and item_key = $3 returning item_key";

/// Raises a started inspection's version; matches no finished one.
pub const TOUCH: &str = "update works.inspections set version = version + 1 where org_id = $1 and inspection_id = $2 and status = 'started' returning inspection_id";

/// Records a stored file as a photo of an inspection's item.
pub const ADD_PHOTO: &str =
    "insert into works.inspection_photos (org_id, attachment_id, inspection_id, item_key) values ($1, $2, $3, $4)";

/// Lists an inspection's photos by item and time: file id, item key, name and size.
pub const PHOTOS: &str = "select p.attachment_id, p.item_key, a.name, a.size from works.inspection_photos p join works.attachments a on a.org_id = p.org_id and a.attachment_id = p.attachment_id where p.org_id = $1 and p.inspection_id = $2 order by p.item_key, a.at, p.attachment_id";

/// Finishes a started inspection with its signature file at a time; returns its id.
pub const FINISH: &str = "update works.inspections set status = 'finished', signature = $3, finished_at = $4, version = version + 1 where org_id = $1 and inspection_id = $2 and status = 'started' returning inspection_id";

/// Forgets a started inspection's photos; the stored files stay.
pub const CLEAR_PHOTOS: &str = "delete from works.inspection_photos where org_id = $1 and inspection_id = $2 and exists (select 1 from works.inspections i where i.org_id = $1 and i.inspection_id = $2 and i.status = 'started')";

/// Deletes a started inspection's items.
pub const CLEAR_ITEMS: &str = "delete from works.inspection_items where org_id = $1 and inspection_id = $2 and exists (select 1 from works.inspections i where i.org_id = $1 and i.inspection_id = $2 and i.status = 'started')";

/// Deletes a started inspection; returns its id.
pub const DISCARD: &str = "delete from works.inspections where org_id = $1 and inspection_id = $2 and status = 'started' returning inspection_id";

/// Lists a person's started inspections by start: id and template name.
pub const MINE: &str = "select inspection_id, template_name from works.inspections where org_id = $1 and inspector = $2 and status = 'started' order by started_at, number";

/// Reads a member's email by their person id.
pub const INSPECTOR: &str = "select email from works.members where org_id = $1 and person_id = $2";
