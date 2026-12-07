create table if not exists works.record_versions (
    org_id text not null references works.orgs (org_id),
    record text not null,
    record_id text not null,
    number bigint not null check (number > 0),
    person_id text,
    operation text,
    at bigint,
    restores bigint,
    fields text not null,
    primary key (org_id, record, record_id, number),
    check ((person_id is null) = (operation is null) and (person_id is null) = (at is null))
);

alter table works.jobs add column if not exists version bigint not null default 1 check (version > 0)
