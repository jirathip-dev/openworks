create table if not exists works.deliveries (
    org_id text not null references works.orgs (org_id),
    delivery_id text not null,
    source text not null,
    reference text not null,
    site_id text,
    job_id text,
    driver text not null,
    day text not null,
    lines text not null,
    status text not null check (status in ('planned', 'delivered', 'not_delivered')),
    receiver text,
    signature text,
    reason text,
    done_at bigint,
    proof text,
    primary key (org_id, delivery_id),
    unique (org_id, source, reference),
    check (site_id is not null or job_id is not null),
    foreign key (org_id, site_id) references works.sites (org_id, site_id),
    foreign key (org_id, job_id) references works.jobs (org_id, job_id),
    foreign key (org_id, signature) references works.attachments (org_id, attachment_id),
    foreign key (org_id, proof) references works.attachments (org_id, attachment_id)
);

create table if not exists works.delivery_photos (
    org_id text not null references works.orgs (org_id),
    attachment_id text not null,
    delivery_id text not null,
    primary key (org_id, attachment_id),
    foreign key (org_id, attachment_id) references works.attachments (org_id, attachment_id),
    foreign key (org_id, delivery_id) references works.deliveries (org_id, delivery_id)
)
