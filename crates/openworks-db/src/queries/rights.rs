/// Reads the right keys a person was given: their worker's team's and their own.
pub const GIVEN: &str = "select t.right_key from works.team_rights t join works.workers w on w.org_id = t.org_id and w.team_id = t.team_id where t.org_id = $1 and w.person_id = $2 union select r.right_key from works.member_rights r join works.members m on m.org_id = r.org_id and m.email = r.email where r.org_id = $1 and m.person_id = $2 order by 1";

/// Reads the right keys a team was given.
pub const TEAM: &str = "select right_key from works.team_rights where org_id = $1 and team_id = $2 order by right_key";

/// Reads every given right: `team` or `person`, the team id or email, then the key.
pub const HELD: &str = "select 'team', team_id, right_key from works.team_rights where org_id = $1 union all select 'person', email, right_key from works.member_rights where org_id = $1 order by 1 desc, 2, 3";

/// Gives a team a right, once.
pub const GIVE_TEAM: &str =
    "insert into works.team_rights (org_id, team_id, right_key) values ($1, $2, $3) on conflict do nothing";

/// Gives a member a right, once.
pub const GIVE_MEMBER: &str =
    "insert into works.member_rights (org_id, email, right_key) values ($1, $2, $3) on conflict do nothing";

/// Takes a right from a team.
pub const TAKE_TEAM: &str = "delete from works.team_rights where org_id = $1 and team_id = $2 and right_key = $3";

/// Takes a right from a member.
pub const TAKE_MEMBER: &str = "delete from works.member_rights where org_id = $1 and email = $2 and right_key = $3";

/// Reads whether an email is a member.
pub const MEMBER: &str = "select email from works.members where org_id = $1 and email = $2";
