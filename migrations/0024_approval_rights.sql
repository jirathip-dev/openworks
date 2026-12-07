alter table works.approval_kinds add column if not exists right_key text not null default 'approve';

alter table works.notifications drop constraint if exists notifications_kind_check, add constraint notifications_kind_check check (kind in ('assigned', 'mentioned', 'waiting', 'clash', 'decided'))
