/// Lists the company's document types by sort: key, name, sort and when it was retired, null while in use.
pub const LIST: &str =
    "select type_key, name, sort, retired_at from works.document_types where org_id = $1 order by sort, type_key";

/// Reads one document type, with the columns `LIST` reads.
pub const GET: &str =
    "select type_key, name, sort, retired_at from works.document_types where org_id = $1 and type_key = $2";

/// Adds a document type by key, or changes its name and sort.
pub const SAVE: &str = "insert into works.document_types (org_id, type_key, name, sort) values ($1, $2, $3, $4) on conflict (org_id, type_key) do update set name = excluded.name, sort = excluded.sort";

/// Retires a document type, keeping the first time it was.
pub const RETIRE: &str = "update works.document_types set retired_at = coalesce(retired_at, $3) where org_id = $1 and type_key = $2 returning type_key";

/// Restores a retired document type.
pub const RESTORE: &str =
    "update works.document_types set retired_at = null where org_id = $1 and type_key = $2 returning type_key";
