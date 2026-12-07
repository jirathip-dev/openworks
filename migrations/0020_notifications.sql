create table if not exists works.notifications (
    org_id text not null references works.orgs (org_id),
    item_id text not null,
    person_id text not null,
    kind text not null check (kind in ('assigned', 'mentioned', 'waiting', 'clash')),
    cause text not null,
    what text not null,
    why text not null,
    link text not null,
    at bigint not null,
    read_at bigint,
    resolved_at bigint,
    primary key (org_id, item_id)
);

create unique index if not exists notifications_live on works.notifications (org_id, person_id, cause) where resolved_at is null
