/// Lists the company's hour kinds in order: key, name and sort.
pub const KINDS: &str = "select kind_key, name, sort from works.hour_kinds where org_id = $1 order by sort, kind_key";

/// Reads one hour kind's key.
pub const KIND: &str = "select kind_key from works.hour_kinds where org_id = $1 and kind_key = $2";

/// Adds an hour kind by key, or changes its name and sort.
pub const KIND_SAVE: &str = "insert into works.hour_kinds (org_id, kind_key, name, sort) values ($1, $2, $3, $4) on conflict (org_id, kind_key) do update set name = excluded.name, sort = excluded.sort";

/// Lists a job's reports by day: id, job, day, number, status, version, why it was voided and the note for its plan.
pub const LIST: &str = "select report_id, job_id, day, number, status, version, void_reason, plan_note from works.daily_reports where org_id = $1 and job_id = $2 order by day";

/// Reads one report, with the columns `LIST` reads.
pub const GET: &str = "select report_id, job_id, day, number, status, version, void_reason, plan_note from works.daily_reports where org_id = $1 and report_id = $2";

/// Reads the id of a job's report on a day.
pub const FIND: &str = "select report_id from works.daily_reports where org_id = $1 and job_id = $2 and day = $3";

/// Adds a job's report on a day with its number, as a draft at version 1.
pub const ADD: &str = "insert into works.daily_reports (org_id, report_id, job_id, day, number, status, version) values ($1, $2, $3, $4, $5, 'draft', 1)";

/// Moves a report to its next version and holds its row; answers the new version.
pub const BUMP: &str =
    "update works.daily_reports set version = version + 1 where org_id = $1 and report_id = $2 returning version";

/// Reads a report's fields: a name, up to three keys and a value a row.
pub const SNAPSHOT: &str = "select 'status', cast(null as text), cast(null as text), cast(null as text), status from works.daily_reports where org_id = $1 and report_id = $2 union all select 'void_reason', null, null, null, void_reason from works.daily_reports where org_id = $1 and report_id = $2 and void_reason is not null union all select 'hours', worker_id, task_id, kind_key, cast(hours as text) from works.report_hours where org_id = $1 and report_id = $2 union all select 'starts', worker_id, task_id, kind_key, starts from works.report_hours where org_id = $1 and report_id = $2 and starts is not null union all select 'ends', worker_id, task_id, kind_key, ends from works.report_hours where org_id = $1 and report_id = $2 and ends is not null union all select 'break', worker_id, task_id, kind_key, cast(break_minutes as text) from works.report_hours where org_id = $1 and report_id = $2 and break_minutes <> 0 union all select 'progress', task_id, null, null, cast(percent as text) from works.report_progress where org_id = $1 and report_id = $2 union all select 'weather', starts, 'ends', null, ends from works.report_weather where org_id = $1 and report_id = $2 union all select 'weather', starts, 'condition', null, condition from works.report_weather where org_id = $1 and report_id = $2 union all select 'issues', cast(line as text), null, null, body from works.report_issues where org_id = $1 and report_id = $2 union all select 'photos', attachment_id, null, null, task_id from works.report_photos where org_id = $1 and report_id = $2 union all select 'plan', task_id, null, null, note from works.report_plan where org_id = $1 and report_id = $2 union all select 'plan_note', null, null, null, plan_note from works.daily_reports where org_id = $1 and report_id = $2 and plan_note <> ''";

/// Moves a report from a status to the next with why it is voided.
pub const MOVE: &str = "update works.daily_reports set status = $3, void_reason = $5 where org_id = $1 and report_id = $2 and status = $4 returning report_id";

/// Deletes a draft report; its details go first.
pub const DISCARD: &str =
    "delete from works.daily_reports where org_id = $1 and report_id = $2 and status = 'draft' returning report_id";

/// Lists a report's hours: worker, task, kind, hundredths of an hour, start, end and break minutes.
pub const HOURS: &str = "select worker_id, task_id, kind_key, hours, starts, ends, break_minutes from works.report_hours where org_id = $1 and report_id = $2 order by worker_id, task_id, kind_key";

/// Removes every hour of a report.
pub const CLEAR_HOURS: &str = "delete from works.report_hours where org_id = $1 and report_id = $2";

/// Adds a report's hours of a worker on a task by kind, with the start, end and break minutes they were worked out from, if any.
pub const ADD_HOURS: &str = "insert into works.report_hours (org_id, report_id, worker_id, task_id, kind_key, hours, starts, ends, break_minutes) values ($1, $2, $3, $4, $5, $6, $7, $8, $9)";

/// Lists the hours with a start and an end on reports not voided on the days from `$2` to `$3`: job, worker, day, start and end.
pub const SHIFTS: &str = "select r.job_id, h.worker_id, r.day, h.starts, h.ends from works.report_hours h join works.daily_reports r on r.org_id = h.org_id and r.report_id = h.report_id where h.org_id = $1 and r.day between $2 and $3 and r.status <> 'voided' and h.starts is not null order by r.day, h.worker_id, r.job_id, h.starts";

/// Lists a report's declared progress: task and percent.
pub const PROGRESS: &str =
    "select task_id, percent from works.report_progress where org_id = $1 and report_id = $2 order by task_id";

/// Removes every declared progress of a report.
pub const CLEAR_PROGRESS: &str = "delete from works.report_progress where org_id = $1 and report_id = $2";

/// Adds a report's declared progress on a task.
pub const ADD_PROGRESS: &str =
    "insert into works.report_progress (org_id, report_id, task_id, percent) values ($1, $2, $3, $4)";

/// Sums a job's hours by report and kind, by day, leaving voided reports out: report, day, kind and hundredths.
pub const BY_DAY: &str = "select r.report_id, r.day, h.kind_key, cast(sum(h.hours) as bigint) from works.daily_reports r join works.report_hours h on h.org_id = r.org_id and h.report_id = r.report_id where r.org_id = $1 and r.job_id = $2 and r.status <> 'voided' group by r.report_id, r.day, h.kind_key order by r.day, h.kind_key";

/// Sums the hundredths of an hour reported on a task.
pub const REPORTED: &str =
    "select cast(coalesce(sum(hours), 0) as bigint) from works.report_hours where org_id = $1 and task_id = $2";

/// Lists a report's hours as a print shows them: worker, task and kind by name, and hundredths of an hour.
pub const PRINTED_HOURS: &str = "select w.name, t.name, k.name, h.hours from works.report_hours h join works.workers w on w.org_id = h.org_id and w.worker_id = h.worker_id join works.tasks t on t.org_id = h.org_id and t.task_id = h.task_id join works.hour_kinds k on k.org_id = h.org_id and k.kind_key = h.kind_key where h.org_id = $1 and h.report_id = $2 order by w.name, t.sort, t.task_id, k.sort, k.kind_key";

/// Lists a report's declared progress as a print shows it: task by name and percent.
pub const PRINTED_PROGRESS: &str = "select t.name, g.percent from works.report_progress g join works.tasks t on t.org_id = g.org_id and t.task_id = g.task_id where g.org_id = $1 and g.report_id = $2 order by t.sort, t.task_id";

/// Lists a report's weather intervals by start: start, end and condition.
pub const WEATHER: &str =
    "select starts, ends, condition from works.report_weather where org_id = $1 and report_id = $2 order by starts";

/// Removes every weather interval of a report.
pub const CLEAR_WEATHER: &str = "delete from works.report_weather where org_id = $1 and report_id = $2";

/// Adds a report's weather interval: start, end and condition.
pub const ADD_WEATHER: &str =
    "insert into works.report_weather (org_id, report_id, starts, ends, condition) values ($1, $2, $3, $4, $5)";

/// Lists the issues a report raised in order: line and body.
pub const ISSUES: &str =
    "select cast(line as text), body from works.report_issues where org_id = $1 and report_id = $2 order by line";

/// Removes every issue a report raised.
pub const CLEAR_ISSUES: &str = "delete from works.report_issues where org_id = $1 and report_id = $2";

/// Adds an issue a report raised, by line.
pub const ADD_ISSUE: &str = "insert into works.report_issues (org_id, report_id, line, body) values ($1, $2, $3, $4)";

/// Counts the issues raised by a job's reports not voided on the days from `$3` to `$4`.
pub const RAISED: &str = "select cast(count(*) as bigint) from works.daily_reports r join works.report_issues i on i.org_id = r.org_id and i.report_id = r.report_id where r.org_id = $1 and r.job_id = $2 and r.day between $3 and $4 and r.status <> 'voided'";

/// Lists a report's photos: file, task, name and size.
pub const PHOTOS: &str = "select p.attachment_id, p.task_id, a.name, a.size from works.report_photos p join works.attachments a on a.org_id = p.org_id and a.attachment_id = p.attachment_id where p.org_id = $1 and p.report_id = $2 order by a.at, p.attachment_id";

/// Records a stored file as a report's photo of a task.
pub const ADD_PHOTO: &str =
    "insert into works.report_photos (org_id, attachment_id, report_id, task_id) values ($1, $2, $3, $4)";

/// Removes every photo of a report; the stored files stay.
pub const CLEAR_PHOTOS: &str = "delete from works.report_photos where org_id = $1 and report_id = $2";

/// Lists the reports still draft or submitted up to a day, oldest first, on the jobs a person reaches.
pub const UNDECIDED: &str = "select r.report_id, r.job_id, r.day, r.status from works.daily_reports r join works.jobs j on j.org_id = r.org_id and j.job_id = r.job_id where r.org_id = $1 and r.status in ('draft', 'submitted') and r.day <= $2 and ($3::text is null or exists (select 1 from works.project_members m where m.org_id = j.org_id and m.project_id = j.project_id and m.person_id = $3)) order by r.day, r.report_id";

/// Lists the tasks a report plans next: task and its note.
pub const PLAN: &str =
    "select task_id, note from works.report_plan where org_id = $1 and report_id = $2 order by task_id";

/// Removes every task a report plans next.
pub const CLEAR_PLAN: &str = "delete from works.report_plan where org_id = $1 and report_id = $2";

/// Adds a task a report plans next, with its note.
pub const ADD_PLAN: &str = "insert into works.report_plan (org_id, report_id, task_id, note) values ($1, $2, $3, $4)";

/// Sets the note for a report's plan as a whole.
pub const PLAN_NOTE: &str = "update works.daily_reports set plan_note = $3 where org_id = $1 and report_id = $2";
