/// Lists a photo's marks, oldest first: id, kind, where it starts and ends in ten-thousandths of the photo, the note's text, its author and the author's name, and when it was made.
pub const MARKS: &str = "select m.mark_id, m.kind, m.at_x, m.at_y, m.to_x, m.to_y, m.body, m.person_id, coalesce((select min(w.name) from works.workers w where w.org_id = m.org_id and w.person_id = m.person_id), (select min(e.email) from works.members e where e.org_id = m.org_id and e.person_id = m.person_id), m.person_id), m.made_at from works.photo_marks m where m.org_id = $1 and m.attachment_id = $2 order by m.made_at, m.mark_id";

/// Reads a mark's photo, author and kind.
pub const MARK: &str =
    "select attachment_id, person_id, kind from works.photo_marks where org_id = $1 and mark_id = $2";

/// Adds an author's mark on a photo; the photo file is never changed.
pub const ADD: &str = "insert into works.photo_marks (org_id, mark_id, attachment_id, person_id, kind, at_x, at_y, to_x, to_y, body, made_at) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)";

/// Moves a mark when the person is its author; answers its id.
pub const MOVE: &str = "update works.photo_marks set at_x = $4, at_y = $5, to_x = $6, to_y = $7 where org_id = $1 and mark_id = $2 and person_id = $3 returning mark_id";

/// Removes a mark when the person is its author; answers its id.
pub const REMOVE: &str =
    "delete from works.photo_marks where org_id = $1 and mark_id = $2 and person_id = $3 returning mark_id";

/// Reads a stored photo: how many marks it has, its after, the photo it is the after of, and 1 when it belongs to a signed inspection.
pub const PHOTO: &str = "select a.attachment_id, (select count(*) from works.photo_marks m where m.org_id = a.org_id and m.attachment_id = a.attachment_id), (select f.after_id from works.photo_afters f where f.org_id = a.org_id and f.before_id = a.attachment_id), (select min(f.before_id) from works.photo_afters f where f.org_id = a.org_id and f.after_id = a.attachment_id), (select count(*) from works.inspection_photos p join works.inspections i on i.org_id = p.org_id and i.inspection_id = p.inspection_id where p.org_id = a.org_id and i.status = 'finished' and (p.attachment_id = a.attachment_id or p.attachment_id in (select f.before_id from works.photo_afters f where f.org_id = a.org_id and f.after_id = a.attachment_id))) from works.attachments a where a.org_id = $1 and a.attachment_id = $2";

/// Sets a photo's after, replacing an earlier one; the earlier file stays stored.
pub const SET_AFTER: &str = "insert into works.photo_afters (org_id, before_id, after_id, person_id, at) values ($1, $2, $3, $4, $5) on conflict (org_id, before_id) do update set after_id = excluded.after_id, person_id = excluded.person_id, at = excluded.at";
