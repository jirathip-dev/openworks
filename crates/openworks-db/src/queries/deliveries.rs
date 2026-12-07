/// Reads a member's role by email.
pub const DRIVER: &str = "select role from works.members where org_id = $1 and email = $2";

/// Adds a planned delivery unless its source already has the reference; returns its id when added.
pub const ADD: &str = "insert into works.deliveries (org_id, delivery_id, source, reference, site_id, job_id, driver, day, lines, status) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'planned') on conflict (org_id, source, reference) do nothing returning delivery_id";

/// Reads one delivery by id: id, source, reference, site, job, driver, day, lines, status, receiver, signature, reason, done time and proof file.
pub const GET: &str = "select delivery_id, source, reference, site_id, job_id, driver, day, lines, status, receiver, signature, reason, done_at, proof from works.deliveries where org_id = $1 and delivery_id = $2";

/// Reads one delivery by its source and reference, with the columns `GET` reads.
pub const FIND: &str = "select delivery_id, source, reference, site_id, job_id, driver, day, lines, status, receiver, signature, reason, done_at, proof from works.deliveries where org_id = $1 and source = $2 and reference = $3";

/// Lists a source's deliveries by day and reference, with the columns `GET` reads.
pub const LIST: &str = "select delivery_id, source, reference, site_id, job_id, driver, day, lines, status, receiver, signature, reason, done_at, proof from works.deliveries where org_id = $1 and source = $2 order by day, reference";

/// Marks a planned delivery delivered: to whom, their signature file, when and the proof file.
pub const DELIVERED: &str = "update works.deliveries set status = 'delivered', receiver = $3, signature = $4, done_at = $5, proof = $6 where org_id = $1 and delivery_id = $2 and status = 'planned' returning delivery_id";

/// Marks a planned delivery not delivered, why and when.
pub const NOT_DELIVERED: &str = "update works.deliveries set status = 'not_delivered', reason = $3, done_at = $4 where org_id = $1 and delivery_id = $2 and status = 'planned' returning delivery_id";

/// Records a stored file as a delivery's photo.
pub const ADD_PHOTO: &str =
    "insert into works.delivery_photos (org_id, attachment_id, delivery_id) values ($1, $2, $3)";

/// Reads a stored file: id, name and size.
pub const FILE: &str =
    "select attachment_id, name, size from works.attachments where org_id = $1 and attachment_id = $2";

/// Lists a driver's planned deliveries on the days from `$3` to `$4` by day and reference: id and day.
pub const DUE: &str = "select d.delivery_id, d.day from works.deliveries d join works.members m on m.org_id = d.org_id and m.email = d.driver where d.org_id = $1 and m.person_id = $2 and d.status = 'planned' and d.day between $3 and $4 order by d.day, d.reference";
