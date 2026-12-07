/// Adds a document of a worker and type with its stored file, expiry, the document it replaces, who added it and when, its number and issue date; rows are never changed or deleted.
pub const ADD: &str = "insert into works.worker_documents (org_id, document_id, worker_id, type_key, attachment_id, expires_on, replaces, added_by, added_at, number, issued_on) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)";

/// Adds an imported document of a worker and type with its stored file or its link, expiry, the document it replaces, who added it and when, its number, issue date and source id; a source id imported already adds nothing.
pub const IMPORT: &str = "insert into works.worker_documents (org_id, document_id, worker_id, type_key, attachment_id, expires_on, replaces, added_by, added_at, number, issued_on, link, source_id) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) on conflict (org_id, source_id) do nothing";

/// Reads the document imported from a source id: id, worker, type and how many documents replace it.
pub const SOURCE: &str = "select d.document_id, d.worker_id, d.type_key, (select count(*) from works.worker_documents n where n.org_id = d.org_id and n.replaces = d.document_id) from works.worker_documents d where d.org_id = $1 and d.source_id = $2";

/// Reads a document while nothing replaces it: id, worker and type.
pub const CURRENT: &str = "select d.document_id, d.worker_id, d.type_key from works.worker_documents d where d.org_id = $1 and d.document_id = $2 and not exists (select 1 from works.worker_documents n where n.org_id = d.org_id and n.replaces = d.document_id)";

/// Reads the stored file of a document, current or earlier; none for a linked one.
pub const FILE: &str = "select attachment_id from works.worker_documents where org_id = $1 and document_id = $2";

/// Reads the number of a document, current or earlier.
pub const NUMBER: &str = "select number from works.worker_documents where org_id = $1 and document_id = $2";

/// Lists the documents a worker holds of a type, current or earlier.
pub const HOLDS: &str =
    "select document_id from works.worker_documents where org_id = $1 and worker_id = $2 and type_key = $3";

/// Lists a worker's current documents in the type list's order: id, type, file name and size, expiry, who added it and when, how many earlier versions it has, its number, issue date and link.
pub const HELD: &str = "select d.document_id, d.type_key, a.name, a.size, d.expires_on, d.added_by, d.added_at, (select count(*) from works.worker_documents e where e.org_id = d.org_id and e.worker_id = d.worker_id and e.type_key = d.type_key) - 1, d.number, d.issued_on, d.link from works.worker_documents d left join works.attachments a on a.org_id = d.org_id and a.attachment_id = d.attachment_id join works.document_types t on t.org_id = d.org_id and t.type_key = d.type_key where d.org_id = $1 and d.worker_id = $2 and not exists (select 1 from works.worker_documents n where n.org_id = d.org_id and n.replaces = d.document_id) order by t.sort, d.type_key";

/// Lists a worker's replaced documents of a type, newest replacement first: id, file name and size, expiry, who added it and when, who replaced it and when, its number, issue date and link.
pub const EARLIER: &str = "select o.document_id, a.name, a.size, o.expires_on, o.added_by, o.added_at, n.added_by, n.added_at, o.number, o.issued_on, o.link from works.worker_documents o join works.worker_documents n on n.org_id = o.org_id and n.replaces = o.document_id left join works.attachments a on a.org_id = o.org_id and a.attachment_id = o.attachment_id where o.org_id = $1 and o.worker_id = $2 and o.type_key = $3 order by n.added_at desc, o.document_id";
