/// Lists a project's jobs not deleted: id, project, number, status, at site, base date, work days, planned start and end, actual start and end, remark, finished and version.
pub const LIST: &str = "select j.job_id, j.project_id, j.number, j.status, j.at_site, j.base_date, j.work_days, j.planned_start, j.planned_end, j.actual_start, j.actual_end, j.remark, j.finished_at, j.version from works.jobs j where j.org_id = $1 and j.project_id = $2 and j.deleted_at is null order by j.job_id";

/// Reads one job, with the columns `LIST` reads.
pub const GET: &str = "select j.job_id, j.project_id, j.number, j.status, j.at_site, j.base_date, j.work_days, j.planned_start, j.planned_end, j.actual_start, j.actual_end, j.remark, j.finished_at, j.version from works.jobs j where j.org_id = $1 and j.job_id = $2 and j.deleted_at is null and ($3::text is null or exists (select 1 from works.project_members m where m.org_id = j.org_id and m.project_id = j.project_id and m.person_id = $3))";

/// Adds a project's job, proposed.
pub const ADD: &str = "insert into works.jobs (org_id, job_id, project_id, status) values ($1, $2, $3, 'proposed')";

/// Changes whether a job is at the site, its calendar, its actual start and its remark.
pub const SAVE: &str = "update works.jobs set at_site = $3, base_date = $4, work_days = $5, actual_start = $6, remark = $7 where org_id = $1 and job_id = $2 returning job_id";

/// Sets a job's planned window.
pub const PLAN: &str =
    "update works.jobs set planned_start = $3, planned_end = $4 where org_id = $1 and job_id = $2 returning job_id";

/// Moves a job to a status with its number, actual end and finished mark.
pub const MOVE: &str = "update works.jobs set status = $3, number = $4, actual_end = $5, finished_at = $6 where org_id = $1 and job_id = $2 returning job_id";

/// Lists the jobs not cancelled nor deleted whose planned window meets the days from `$2` to `$3`, by start, with the columns `LIST` reads.
pub const BOARD: &str = "select j.job_id, j.project_id, j.number, j.status, j.at_site, j.base_date, j.work_days, j.planned_start, j.planned_end, j.actual_start, j.actual_end, j.remark, j.finished_at, j.version from works.jobs j where j.org_id = $1 and j.status <> 'cancelled' and j.deleted_at is null and j.planned_start <= $3 and j.planned_end >= $2 and ($4::text is null or exists (select 1 from works.project_members m where m.org_id = j.org_id and m.project_id = j.project_id and m.person_id = $4)) order by j.planned_start, j.job_id";

/// Adds the job a host knows by a reference, with its status, number and planned window, unless it is there; returns its id either way.
pub const IMPORT: &str = "with added as (insert into works.jobs (org_id, job_id, project_id, status, number, planned_start, planned_end, host_ref) values ($1, $2, $3, $4, $5, $6, $7, $8) on conflict (org_id, host_ref) do nothing returning job_id) select job_id from added union all select job_id from works.jobs where org_id = $1 and host_ref = $8";

/// Reads a report of a job, if it has one.
pub const REPORTED: &str = "select report_id from works.daily_reports where org_id = $1 and job_id = $2 limit 1";

/// Deletes a job, keeping the first time it was; answers its id.
pub const DELETE: &str =
    "update works.jobs set deleted_at = coalesce(deleted_at, $3) where org_id = $1 and job_id = $2 returning job_id";

/// Deletes the jobs of a deleted project not deleted yet, at the time the project was.
pub const DELETE_OF: &str = "update works.jobs j set deleted_at = p.deleted_at from works.projects p where p.org_id = $1 and p.project_id = $2 and j.org_id = p.org_id and j.project_id = p.project_id and j.deleted_at is null";

/// Restores a deleted job unless its project is deleted; answers its id.
pub const RESTORE: &str = "update works.jobs j set deleted_at = null where j.org_id = $1 and j.job_id = $2 and exists (select 1 from works.projects p where p.org_id = j.org_id and p.project_id = j.project_id and p.deleted_at is null) returning j.job_id";

/// Restores the jobs deleted with their project, before the project is restored.
pub const RESTORE_OF: &str = "update works.jobs j set deleted_at = null from works.projects p where p.org_id = $1 and p.project_id = $2 and j.org_id = p.org_id and j.project_id = p.project_id and j.deleted_at = p.deleted_at";

/// Moves a job to its next version and holds its row; answers the new version.
pub const BUMP: &str =
    "update works.jobs set version = version + 1 where org_id = $1 and job_id = $2 returning version";

/// Reads a job's fields: a name, up to three keys and a value a row.
pub const SNAPSHOT: &str = "select f.name, cast(null as text), cast(null as text), cast(null as text), f.value from works.jobs j cross join lateral (values ('status', j.status), ('number', j.number), ('at_site', cast(j.at_site as text)), ('base_date', j.base_date), ('work_days', j.work_days), ('planned_start', j.planned_start), ('planned_end', j.planned_end), ('actual_start', j.actual_start), ('actual_end', j.actual_end), ('remark', j.remark), ('finished_at', cast(j.finished_at as text))) as f (name, value) where j.org_id = $1 and j.job_id = $2 and f.value is not null";
