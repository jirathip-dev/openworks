alter table works.job_orders add column if not exists received_by text;

alter table works.job_orders add column if not exists received_at bigint;

update works.approvals a set state = 'reset' where a.kind_key = 'job_order' and a.state = 'pending' and not exists (select 1 from works.approval_kinds k where k.org_id = a.org_id and k.kind_key = a.kind_key)
