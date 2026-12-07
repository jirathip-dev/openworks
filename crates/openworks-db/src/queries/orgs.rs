/// Lists the orgs the caller reads: id and name.
pub const LIST: &str = "select org_id, name from works.orgs where org_id = $1 order by org_id";

/// Renames the caller's org.
pub const RENAME: &str = "update works.orgs set name = $2 where org_id = $1";

/// Lists every org, for due work.
pub const ALL: &str = "select org_id from works.orgs";

/// Reads the caller's org's offset from UTC in minutes.
pub const UTC_OFFSET: &str = "select utc_offset_minutes from works.orgs where org_id = $1";

/// Sets the caller's org's offset from UTC in minutes.
pub const SET_UTC_OFFSET: &str = "update works.orgs set utc_offset_minutes = $2 where org_id = $1";
