create table if not exists works.photo_marks (
    org_id text not null references works.orgs (org_id),
    mark_id text not null,
    attachment_id text not null,
    person_id text not null,
    kind text not null check (kind in ('arrow', 'ellipse', 'text')),
    at_x bigint not null check (at_x between 0 and 10000),
    at_y bigint not null check (at_y between 0 and 10000),
    to_x bigint check (to_x between 0 and 10000),
    to_y bigint check (to_y between 0 and 10000),
    body text not null default '',
    made_at bigint not null,
    primary key (org_id, mark_id),
    check ((to_x is null) = (to_y is null)),
    check ((kind = 'text') = (to_x is null)),
    check ((kind = 'text') = (body <> '')),
    foreign key (org_id, attachment_id) references works.attachments (org_id, attachment_id)
);

create index if not exists photo_marks_photo on works.photo_marks (org_id, attachment_id);

create table if not exists works.photo_afters (
    org_id text not null references works.orgs (org_id),
    before_id text not null,
    after_id text not null,
    person_id text not null,
    at bigint not null,
    primary key (org_id, before_id),
    check (before_id <> after_id),
    foreign key (org_id, before_id) references works.attachments (org_id, attachment_id),
    foreign key (org_id, after_id) references works.attachments (org_id, attachment_id)
)
