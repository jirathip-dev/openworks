/// Lists the company's document types by sort: key, name and sort.
pub const LIST: &str =
    "select type_key, name, sort from works.document_types where org_id = $1 order by sort, type_key";

/// Reads one document type, with the columns `LIST` reads.
pub const GET: &str = "select type_key, name, sort from works.document_types where org_id = $1 and type_key = $2";

/// Adds a document type by key, or changes its name and sort.
pub const SAVE: &str = "insert into works.document_types (org_id, type_key, name, sort) values ($1, $2, $3, $4) on conflict (org_id, type_key) do update set name = excluded.name, sort = excluded.sort";
