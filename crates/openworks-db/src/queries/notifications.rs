/// Lists the items no cause has left yet: person and cause.
pub const LIVE: &str = "select person_id, cause from works.notifications where org_id = $1 and resolved_at is null";

/// Adds an item for a person: its id, kind, cause, what, why, link and time.
pub const ADD: &str = "insert into works.notifications (org_id, item_id, person_id, kind, cause, what, why, link, at) values ($1, $2, $3, $4, $5, $6, $7, $8, $9)";

/// Resolves a person's live item whose cause went away, at a time.
pub const RESOLVE: &str = "update works.notifications set resolved_at = $4 where org_id = $1 and person_id = $2 and cause = $3 and resolved_at is null";

/// Lists the members tied to a person: person and role.
pub const PEOPLE: &str =
    "select person_id, role from works.members where org_id = $1 and person_id is not null order by person_id";

/// Lists each pending approval with every member tied to a person but its requester: approval, kind, subject, person, role, how often they are on its project and a manpower request's open issues.
pub const WAITING: &str = "select a.approval_id, a.kind_key, a.subject, m.person_id, m.role, (select count(*) from works.project_members p where p.org_id = a.org_id and p.project_id = a.project_id and p.person_id = m.person_id), (select case count(*) when 0 then '' when 1 then '1 open issue: ' else count(*) || ' open issues: ' end || coalesce(string_agg(i.body, '; ' order by i.raised_at, i.issue_id), '') from works.job_issues i where i.org_id = a.org_id and a.kind_key = 'manpower_request' and i.request_id = a.subject and i.done_at is null) from works.approvals a join works.members m on m.org_id = a.org_id where a.org_id = $1 and a.state = 'pending' and m.person_id is not null and m.person_id <> a.asked_by order by a.approval_id, m.person_id";

/// Lists the right keys given to people, by their worker's team or to them: person and key.
pub const GRANTED: &str = "select w.person_id, t.right_key from works.team_rights t join works.workers w on w.org_id = t.org_id and w.team_id = t.team_id where t.org_id = $1 and w.person_id is not null union select m.person_id, r.right_key from works.member_rights r join works.members m on m.org_id = r.org_id and m.email = r.email where r.org_id = $1 and m.person_id is not null order by 1, 2";

/// Lists the approved or rejected approvals with their requester: approval, kind, subject, state and person.
pub const DECIDED: &str = "select approval_id, kind_key, subject, state, asked_by from works.approvals where org_id = $1 and state in ('approved', 'rejected') order by approval_id";

/// Lists the seats of jobs not cancelled or finished whose worker is a person: seat, job, title and person.
pub const SEATED: &str = "select s.seat_id, s.job_id, s.title, w.person_id from works.seats s join works.workers w on w.org_id = s.org_id and w.worker_id = s.worker_id join works.jobs j on j.org_id = s.org_id and j.job_id = s.job_id where s.org_id = $1 and w.person_id is not null and j.status not in ('cancelled', 'finished') order by s.seat_id";

/// Lists the jobs not cancelled with a worker who also works another job not cancelled on one of its days: job and project.
pub const CLASHING: &str = "select distinct s.job_id, j.project_id from works.seat_days d join works.seats s on s.org_id = d.org_id and s.seat_id = d.seat_id join works.jobs j on j.org_id = s.org_id and j.job_id = s.job_id where d.org_id = $1 and j.status <> 'cancelled' and exists (select 1 from works.seat_days od join works.seats os on os.org_id = od.org_id and os.seat_id = od.seat_id join works.jobs oj on oj.org_id = os.org_id and oj.job_id = os.job_id where od.org_id = d.org_id and od.day = d.day and os.worker_id = s.worker_id and os.job_id <> s.job_id and oj.status <> 'cancelled') order by s.job_id";

/// Lists the live bookings another live booking of their thing meets: booking, job and project.
pub const DOUBLE_BOOKED: &str = "select b.booking_id, b.job_id, j.project_id from works.equipment_bookings b join works.jobs j on j.org_id = b.org_id and j.job_id = b.job_id where b.org_id = $1 and b.status = 'booked' and exists (select 1 from works.equipment_bookings o where o.org_id = b.org_id and o.equipment_id = b.equipment_id and o.booking_id <> b.booking_id and o.status = 'booked' and o.starts_on <= b.ends_on and o.ends_on >= b.starts_on) order by b.booking_id";

/// Lists who an approval's asking or deciding note names as `@` and their email: approval, kind, subject and person.
pub const MENTIONED: &str = "select a.approval_id, a.kind_key, a.subject, m.person_id from works.approvals a join works.members m on m.org_id = a.org_id where a.org_id = $1 and m.person_id is not null and position('@' || m.email in lower(a.asked_note || ' ' || coalesce(a.decided_note, ''))) > 0 order by a.approval_id, m.person_id";

/// Lists a person's live items, newest first: id, kind, what, why, link, time and when they read it.
pub const LIST: &str = "select item_id, kind, what, why, link, at, read_at from works.notifications where org_id = $1 and person_id = $2 and resolved_at is null order by at desc, item_id desc";

/// Marks a person's item read at a time unless it was; returns its id when it is theirs.
pub const READ: &str = "update works.notifications set read_at = coalesce(read_at, $4) where org_id = $1 and person_id = $2 and item_id = $3 returning item_id";

/// Marks every live unread item of a person read at a time; returns their ids.
pub const READ_ALL: &str = "update works.notifications set read_at = $3 where org_id = $1 and person_id = $2 and resolved_at is null and read_at is null returning item_id";
