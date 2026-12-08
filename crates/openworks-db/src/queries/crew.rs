/// Lists a report's crew rows in order: id, position, planned and worked hundredths of an hour, worker, whether present and the request line it came from.
pub const LIST: &str = "select c.row_id, c.position, l.hours, c.hours, c.worker_id, c.present, c.line_id from works.report_crew c left join works.manpower_request_lines l on l.org_id = c.org_id and l.line_id = c.line_id where c.org_id = $1 and c.report_id = $2 order by c.sort";

/// Reads one crew row: id, report, worker, whether present and hours.
pub const GET: &str =
    "select row_id, report_id, worker_id, present, hours from works.report_crew where org_id = $1 and row_id = $2";

/// Reads the last place of a report's crew rows, 0 with none.
pub const LAST: &str =
    "select coalesce(max(sort), 0)::bigint from works.report_crew where org_id = $1 and report_id = $2";

/// Adds a crew row to a report: id, report, place, position, hours, whether present, worker and request line.
pub const ADD: &str = "insert into works.report_crew (org_id, row_id, report_id, sort, position, hours, present, worker_id, line_id) values ($1, $2, $3, $4, $5, $6, $7, $8, $9)";

/// Sets a crew row's worker, whether present and hours; returns its id.
pub const SET: &str = "update works.report_crew set worker_id = $3, present = $4, hours = $5 where org_id = $1 and row_id = $2 returning row_id";

/// Removes one crew row; returns its id.
pub const REMOVE: &str = "delete from works.report_crew where org_id = $1 and row_id = $2 returning row_id";

/// Lists the lines of a job's approved requests for a day, in order: id, title, heads, hours and worker.
pub const PLANNED: &str = "select l.line_id, l.title, l.heads, l.hours, l.worker_id from works.manpower_request_lines l join works.manpower_requests r on r.org_id = l.org_id and r.request_id = l.request_id join works.manpower_request_days d on d.org_id = r.org_id and d.request_id = r.request_id where l.org_id = $1 and r.job_id = $2 and d.day = $3 and r.status = 'approved' order by r.asked_at, r.request_id, l.sort";
