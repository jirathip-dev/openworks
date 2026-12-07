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

/// Reads the caller's org's name and letterhead: its image file, company name and address lines.
pub const LETTERHEAD: &str =
    "select name, letterhead_image, letterhead_name, letterhead_address from works.orgs where org_id = $1";

/// Sets the caller's org's letterhead: its image file, company name and address lines, each null for none.
pub const SET_LETTERHEAD: &str =
    "update works.orgs set letterhead_image = $2, letterhead_name = $3, letterhead_address = $4 where org_id = $1";
