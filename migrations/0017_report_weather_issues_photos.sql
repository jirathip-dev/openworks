create table if not exists works.report_weather (
    org_id text not null references works.orgs (org_id),
    report_id text not null,
    starts text not null,
    ends text not null,
    condition text not null,
    primary key (org_id, report_id, starts),
    check (starts < ends),
    foreign key (org_id, report_id) references works.daily_reports (org_id, report_id)
);

create table if not exists works.report_issues (
    org_id text not null references works.orgs (org_id),
    report_id text not null,
    line bigint not null check (line > 0),
    body text not null,
    primary key (org_id, report_id, line),
    foreign key (org_id, report_id) references works.daily_reports (org_id, report_id)
);

create table if not exists works.report_photos (
    org_id text not null references works.orgs (org_id),
    attachment_id text not null,
    report_id text not null,
    task_id text not null,
    primary key (org_id, attachment_id),
    foreign key (org_id, attachment_id) references works.attachments (org_id, attachment_id),
    foreign key (org_id, report_id) references works.daily_reports (org_id, report_id),
    foreign key (org_id, task_id) references works.tasks (org_id, task_id)
)
