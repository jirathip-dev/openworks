/// Lists the document types a job requires in the type list's order: seat title (empty for every seat) and type.
pub const LIST: &str = "select r.title, r.type_key from works.required_documents r join works.document_types t on t.org_id = r.org_id and t.type_key = r.type_key where r.org_id = $1 and r.job_id = $2 order by t.sort, r.type_key, r.title";

/// Removes every document type a job requires.
pub const CLEAR: &str = "delete from works.required_documents where org_id = $1 and job_id = $2";

/// Adds a document type a job requires of the seats with a title, or of every seat for the empty title.
pub const ADD: &str = "insert into works.required_documents (org_id, job_id, title, type_key) values ($1, $2, $3, $4)";
