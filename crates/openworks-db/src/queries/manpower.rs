/// Lists a job's manpower requests, newest first: id, job, status, note, who asked, when, its days comma-separated, its heads and, once declined, the approver's note.
pub const LIST: &str = "select r.request_id, r.job_id, r.status, r.note, r.asked_by, r.asked_at, (select coalesce(string_agg(d.day, ',' order by d.day), '') from works.manpower_request_days d where d.org_id = r.org_id and d.request_id = r.request_id) as days, (select coalesce(sum(l.heads), 0)::bigint from works.manpower_request_lines l where l.org_id = r.org_id and l.request_id = r.request_id) as heads, case when r.status = 'declined' then (select a.decided_note from works.approvals a where a.org_id = r.org_id and a.kind_key = 'manpower_request' and a.subject = r.request_id and a.state = 'rejected' order by a.decided_at desc limit 1) end as declined from works.manpower_requests r where r.org_id = $1 and r.job_id = $2 order by r.asked_at desc, r.request_id";

/// Reads one manpower request, with the columns `LIST` reads.
pub const GET: &str = "select r.request_id, r.job_id, r.status, r.note, r.asked_by, r.asked_at, (select coalesce(string_agg(d.day, ',' order by d.day), '') from works.manpower_request_days d where d.org_id = r.org_id and d.request_id = r.request_id) as days, (select coalesce(sum(l.heads), 0)::bigint from works.manpower_request_lines l where l.org_id = r.org_id and l.request_id = r.request_id) as heads, case when r.status = 'declined' then (select a.decided_note from works.approvals a where a.org_id = r.org_id and a.kind_key = 'manpower_request' and a.subject = r.request_id and a.state = 'rejected' order by a.decided_at desc limit 1) end as declined from works.manpower_requests r where r.org_id = $1 and r.request_id = $2";

/// Adds a draft request to a job with its note, who asked and when.
pub const ADD: &str = "insert into works.manpower_requests (org_id, request_id, job_id, status, note, asked_by, asked_at) values ($1, $2, $3, 'draft', $4, $5, $6)";

/// Changes a request's status, note, who asked and when, if it is still in the status bound last; returns its id.
pub const SAVE: &str = "update works.manpower_requests set status = $3, note = $4, asked_by = $5, asked_at = $6 where org_id = $1 and request_id = $2 and status = $7 returning request_id";

/// Moves a request from the status bound last to another; returns its id.
pub const MOVE: &str = "update works.manpower_requests set status = $3 where org_id = $1 and request_id = $2 and status = $4 returning request_id";

/// Lists the days a request asks for.
pub const DAYS: &str = "select day from works.manpower_request_days where org_id = $1 and request_id = $2 order by day";

/// Removes every day of a request.
pub const CLEAR_DAYS: &str = "delete from works.manpower_request_days where org_id = $1 and request_id = $2";

/// Adds a day a request asks for.
pub const ADD_DAY: &str = "insert into works.manpower_request_days (org_id, request_id, day) values ($1, $2, $3)";

/// Lists a request's lines in order: id, title, heads, hours, worker and the seats it became comma-separated.
pub const LINES: &str = "select l.line_id, l.title, l.heads, l.hours, l.worker_id, (select coalesce(string_agg(s.seat_id, ',' order by s.seat_id), '') from works.manpower_request_seats s where s.org_id = l.org_id and s.line_id = l.line_id) as seats from works.manpower_request_lines l where l.org_id = $1 and l.request_id = $2 order by l.sort";

/// Removes every line of a request.
pub const CLEAR_LINES: &str = "delete from works.manpower_request_lines where org_id = $1 and request_id = $2";

/// Adds a line to a request: its id, place, title, heads, hours and worker.
pub const ADD_LINE: &str = "insert into works.manpower_request_lines (org_id, line_id, request_id, sort, title, heads, hours, worker_id) values ($1, $2, $3, $4, $5, $6, $7, $8)";

/// Records that a seat came from a request line.
pub const LINK: &str = "insert into works.manpower_request_seats (org_id, seat_id, line_id) values ($1, $2, $3)";

/// Deletes a draft request; returns its id.
pub const DISCARD: &str = "delete from works.manpower_requests where org_id = $1 and request_id = $2 and status = 'draft' returning request_id";

/// Reads one request line: id, request, title, heads, hours and worker.
pub const LINE: &str = "select line_id, request_id, title, heads, hours, worker_id from works.manpower_request_lines where org_id = $1 and line_id = $2";

/// Reads the last place of a request's lines, 0 with none.
pub const LAST: &str =
    "select coalesce(max(sort), 0)::bigint from works.manpower_request_lines where org_id = $1 and request_id = $2";

/// Names the worker of a line asking for one head, keeping its title and hours; returns its id.
pub const NAME: &str = "update works.manpower_request_lines set worker_id = $3 where org_id = $1 and line_id = $2 and heads = 1 returning line_id";
