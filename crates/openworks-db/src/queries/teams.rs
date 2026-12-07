/// Lists the org's teams by name, retired ones when `$2` is 1, else the others: id and name.
pub const LIST: &str = "select team_id, name from works.teams where org_id = $1 and (retired_at is not null) = ($2::bigint = 1) order by name, team_id";

/// Reads one team, with the columns `LIST` reads.
pub const GET: &str = "select team_id, name from works.teams where org_id = $1 and team_id = $2";

/// Adds a team with its name.
pub const ADD: &str = "insert into works.teams (org_id, team_id, name) values ($1, $2, $3)";

/// Renames a team.
pub const SAVE: &str = "update works.teams set name = $3 where org_id = $1 and team_id = $2 returning team_id";

/// Retires a team, keeping the first time it was.
pub const RETIRE: &str =
    "update works.teams set retired_at = coalesce(retired_at, $3) where org_id = $1 and team_id = $2 returning team_id";

/// Restores a retired team.
pub const RESTORE: &str =
    "update works.teams set retired_at = null where org_id = $1 and team_id = $2 returning team_id";
