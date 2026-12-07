/// Lists a record's kept versions by number: number as text, number, who, when, the operation and the number it restores.
pub const LIST: &str = "select cast(number as text), number, person_id, at, operation, restores from works.record_versions where org_id = $1 and record = $2 and record_id = $3 order by number";

/// Reads one kept version's fields.
pub const GET: &str =
    "select fields from works.record_versions where org_id = $1 and record = $2 and record_id = $3 and number = $4";

/// Reads a record's latest kept version: its number and fields.
pub const LATEST: &str = "select number, fields from works.record_versions where org_id = $1 and record = $2 and record_id = $3 order by number desc limit 1";

/// Keeps a record's version: its number, who, the operation, when, the number it restores and its fields.
pub const KEEP: &str = "insert into works.record_versions (org_id, record, record_id, number, person_id, operation, at, restores, fields) values ($1, $2, $3, $4, $5, $6, $7, $8, $9)";

/// Removes every kept version of a record.
pub const FORGET: &str = "delete from works.record_versions where org_id = $1 and record = $2 and record_id = $3";
