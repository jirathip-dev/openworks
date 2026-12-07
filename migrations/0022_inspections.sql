create table if not exists works.inspection_templates (
    org_id text not null references works.orgs (org_id),
    template_id text not null,
    name text not null,
    version bigint not null check (version > 0),
    items text not null,
    primary key (org_id, template_id)
);

create table if not exists works.inspections (
    org_id text not null references works.orgs (org_id),
    inspection_id text not null,
    number text not null,
    site_id text,
    job_id text,
    template_key text not null,
    template_name text not null,
    template_version bigint not null,
    inspector text not null,
    status text not null check (status in ('started', 'finished')),
    started_at bigint not null,
    finished_at bigint,
    signature text,
    version bigint not null check (version > 0),
    primary key (org_id, inspection_id),
    unique (org_id, number),
    check ((site_id is null) <> (job_id is null)),
    check ((status = 'finished') = (signature is not null)),
    check ((status = 'finished') = (finished_at is not null)),
    foreign key (org_id, site_id) references works.sites (org_id, site_id),
    foreign key (org_id, job_id) references works.jobs (org_id, job_id),
    foreign key (org_id, signature) references works.attachments (org_id, attachment_id)
);

create table if not exists works.inspection_items (
    org_id text not null references works.orgs (org_id),
    inspection_id text not null,
    item_key text not null,
    line bigint not null check (line > 0),
    kind text not null,
    label text not null,
    guidance text not null default '',
    answer text not null default '',
    note text not null default '',
    flag text not null default '',
    answered_at bigint,
    primary key (org_id, inspection_id, item_key),
    unique (org_id, inspection_id, line),
    foreign key (org_id, inspection_id) references works.inspections (org_id, inspection_id)
);

create table if not exists works.inspection_photos (
    org_id text not null references works.orgs (org_id),
    attachment_id text not null,
    inspection_id text not null,
    item_key text not null,
    primary key (org_id, attachment_id),
    foreign key (org_id, attachment_id) references works.attachments (org_id, attachment_id),
    foreign key (org_id, inspection_id, item_key) references works.inspection_items (org_id, inspection_id, item_key)
)
