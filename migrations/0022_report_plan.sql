alter table works.daily_reports add column if not exists plan_note text not null default '';

create table if not exists works.report_plan (
    org_id text not null references works.orgs (org_id),
    report_id text not null,
    task_id text not null,
    note text not null,
    primary key (org_id, report_id, task_id),
    foreign key (org_id, report_id) references works.daily_reports (org_id, report_id),
    foreign key (org_id, task_id) references works.tasks (org_id, task_id)
)
