alter table works.daily_reports add column if not exists deleted_at bigint;

update works.daily_reports r
set deleted_at = coalesce(
    (select max(v.at) from works.record_versions v where v.org_id = r.org_id and v.record = 'daily_reports' and v.record_id = r.report_id),
    0
)
where to_jsonb(r) ->> 'status' = 'voided' and r.deleted_at is null;

alter table works.daily_reports drop column if exists status;

alter table works.daily_reports drop column if exists void_reason
