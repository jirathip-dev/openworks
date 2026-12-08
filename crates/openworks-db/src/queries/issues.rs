/// Reads one issue: id, job, body, who raised it and when, its request or report, who closed it and when, and the report it was closed on.
pub const GET: &str = "select issue_id, job_id, body, raised_by, raised_at, request_id, report_id, done_by, done_at, done_report_id from works.job_issues where org_id = $1 and issue_id = $2";

/// Lists a request's issues, oldest first, with the columns `GET` reads.
pub const OF_REQUEST: &str = "select issue_id, job_id, body, raised_by, raised_at, request_id, report_id, done_by, done_at, done_report_id from works.job_issues where org_id = $1 and request_id = $2 order by raised_at, issue_id";

/// Lists a report's issues, oldest first, with the columns `GET` reads: those it raised or closed, and the open ones of its job's sent or approved requests for its day (`$3` job, `$4` day).
pub const OF_REPORT: &str = "select i.issue_id, i.job_id, i.body, i.raised_by, i.raised_at, i.request_id, i.report_id, i.done_by, i.done_at, i.done_report_id from works.job_issues i where i.org_id = $1 and (i.report_id = $2 or i.done_report_id = $2 or (i.done_at is null and i.request_id in (select r.request_id from works.manpower_requests r join works.manpower_request_days d on d.org_id = r.org_id and d.request_id = r.request_id where r.org_id = $1 and r.job_id = $3 and d.day = $4 and r.status in ('submitted', 'approved')))) order by i.raised_at, i.issue_id";

/// Lists a job's open issues, oldest first, with the columns `GET` reads.
pub const OPEN: &str = "select issue_id, job_id, body, raised_by, raised_at, request_id, report_id, done_by, done_at, done_report_id from works.job_issues where org_id = $1 and job_id = $2 and done_at is null order by raised_at, issue_id";

/// Raises an issue on a job from a request or a report: id, job, body, who, when, request and report.
pub const RAISE: &str = "insert into works.job_issues (org_id, issue_id, job_id, body, raised_by, raised_at, request_id, report_id) values ($1, $2, $3, $4, $5, $6, $7, $8)";

/// Changes an issue's body; returns its id.
pub const EDIT: &str = "update works.job_issues set body = $3 where org_id = $1 and issue_id = $2 returning issue_id";

/// Closes an issue by whom, when and on which report, or opens it again with nulls; returns its id.
pub const TICK: &str = "update works.job_issues set done_by = $3, done_at = $4, done_report_id = $5 where org_id = $1 and issue_id = $2 returning issue_id";

/// Removes every issue of a request.
pub const CLEAR_REQUEST: &str = "delete from works.job_issues where org_id = $1 and request_id = $2";
