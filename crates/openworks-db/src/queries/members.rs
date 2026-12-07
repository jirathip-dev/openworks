/// Reads the role of the member tied to a person, unless they are retired.
pub const FIND: &str = "select role from works.members where org_id = $1 and person_id = $2 and retired_at is null";

/// Ties the member added by an email to the person signing in, once.
pub const TIE: &str = "update works.members set person_id = $2 where org_id = $1 and email = $3 and person_id is null and retired_at is null returning role";

/// Reads every member's email and role, of the retired ones when `$2` is 1, else of the others.
pub const LIST: &str = "select email, role from works.members where org_id = $1 and (retired_at is not null) = ($2::bigint = 1) order by email";

/// Reads the emails of the members not retired who hold a role.
pub const HOLDING: &str = "select email from works.members where org_id = $1 and role = $2 and retired_at is null";

/// Adds a member by email, or changes their role.
pub const SET: &str = "insert into works.members (org_id, email, role) values ($1, $2, $3) on conflict (org_id, email) do update set role = excluded.role";

/// Removes a member by email.
pub const REMOVE: &str = "delete from works.members where org_id = $1 and email = $2";

/// Retires a member by email, keeping the first time they were; answers the email.
pub const RETIRE: &str =
    "update works.members set retired_at = coalesce(retired_at, $3) where org_id = $1 and email = $2 returning email";

/// Restores a retired member by email with the role they held; answers the email.
pub const RESTORE: &str = "update works.members set retired_at = null where org_id = $1 and email = $2 returning email";

/// Reads a person's name: their worker's name, else their member email, else nothing.
pub const NAME: &str = "select coalesce((select w.name from works.workers w where w.org_id = $1 and w.person_id = $2), (select m.email from works.members m where m.org_id = $1 and m.person_id = $2))";
