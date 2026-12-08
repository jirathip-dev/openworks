/// Reads whether a company's own kind asks for a signature and the right that decides it.
pub const KIND: &str = "select signature, right_key from works.approval_kinds where org_id = $1 and kind_key = $2";

/// Adds a company's own kind, or changes whether it asks for a signature and the right that decides it.
pub const SAVE_KIND: &str = "insert into works.approval_kinds (org_id, kind_key, signature, right_key) values ($1, $2, $3, $4) on conflict (org_id, kind_key) do update set signature = excluded.signature, right_key = excluded.right_key";

/// Asks for an approval, on a project or none, unless one of its kind on its subject is pending or approved; returns its id when asked.
pub const REQUEST: &str = "insert into works.approvals (org_id, approval_id, kind_key, subject, state, asked_by, asked_at, asked_note, project_id) values ($1, $2, $3, $4, 'pending', $5, $6, $7, $8) on conflict (org_id, kind_key, subject) where state in ('pending', 'approved') do nothing returning approval_id";

/// Reads the kind, project, requester and subject of a pending approval.
pub const OPEN: &str = "select kind_key, project_id, asked_by, subject from works.approvals where org_id = $1 and approval_id = $2 and state = 'pending'";

/// Closes the pending approval of a kind on a subject, as reset; returns its id when there was one.
pub const CLOSE: &str = "update works.approvals set state = 'reset' where org_id = $1 and kind_key = $2 and subject = $3 and state = 'pending' returning approval_id";

/// Records an assistant's proposed decision on a pending approval.
pub const PROPOSE: &str = "update works.approvals set proposed = $3, proposed_by = $4, proposed_note = $5 where org_id = $1 and approval_id = $2 and state = 'pending'";

/// Decides a pending approval: approved or rejected, by whom, when, the note and the signature file.
pub const DECIDE: &str = "update works.approvals set state = $3, decided_by = $4, decided_at = $5, decided_note = $6, signature = $7 where org_id = $1 and approval_id = $2 and state = 'pending'";

/// Sets the approved approvals of an edited subject back to pending, their decision cleared; returns their ids.
pub const REOPEN: &str = "update works.approvals set state = 'pending', proposed = null, proposed_by = null, proposed_note = null, decided_by = null, decided_at = null, decided_note = null, signature = null where org_id = $1 and subject = $2 and state = 'approved' returning approval_id";

/// Resets an approved approval to none unless it is of the kind bound last; returns its id when it was approved.
pub const RESET: &str = "update works.approvals set state = 'reset' where org_id = $1 and approval_id = $2 and state = 'approved' and kind_key <> $3 returning approval_id";

/// Lists the pending approvals, oldest first, with any assistant's proposal and a manpower request's open issues; with a person, only those on their projects.
pub const PENDING: &str = "select a.approval_id, a.kind_key, a.subject, a.asked_by, a.asked_note, a.proposed, a.proposed_note, (select case count(*) when 0 then '' when 1 then '1 open issue: ' else count(*) || ' open issues: ' end || coalesce(string_agg(i.body, '; ' order by i.raised_at, i.issue_id), '') from works.job_issues i where i.org_id = a.org_id and a.kind_key = 'manpower_request' and i.request_id = a.subject and i.done_at is null) from works.approvals a where org_id = $1 and state = 'pending' and ($2::text is null or project_id in (select m.project_id from works.project_members m where m.org_id = $1 and m.person_id = $2)) order by asked_at, approval_id";

/// Lists the latest decided approvals, newest first; with a person, only those on their projects.
pub const RECENT: &str = "select approval_id, kind_key, subject, state, decided_by, decided_note, signature from works.approvals where org_id = $1 and decided_at is not null and ($2::text is null or project_id in (select m.project_id from works.project_members m where m.org_id = $1 and m.person_id = $2)) order by decided_at desc, approval_id limit 50";
