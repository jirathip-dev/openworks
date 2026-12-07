update works.events e
set body = '{"id":' || to_json(a.attachment_id)::text
    || ',"name":' || to_json(a.name)::text
    || ',"type":' || to_json(coalesce(lower(substring(a.name from '\.([^.]*)$')), ''))::text
    || ',"size":' || a.size::text || '}'
from works.attachments a
where a.org_id = e.org_id
    and a.at = e.at
    and strpos(e.body, E'\n') > 0
    and (
        (e.kind = 'files.attach' and a.tag = split_part(e.body, E'\n', 1) and a.name = split_part(e.body, E'\n', 2))
        or (
            e.kind = 'daily_reports.photo_add'
            and a.tag = 'daily_reports/' || split_part(e.body, E'\n', 1)
            and a.name = split_part(e.body, E'\n', 3)
        )
    )
