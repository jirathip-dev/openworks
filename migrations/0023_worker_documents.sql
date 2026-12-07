create table if not exists works.document_types (
    org_id text not null references works.orgs (org_id),
    type_key text not null,
    name text not null,
    sort bigint not null,
    primary key (org_id, type_key)
);

create table if not exists works.worker_documents (
    org_id text not null references works.orgs (org_id),
    document_id text not null,
    worker_id text not null,
    type_key text not null,
    attachment_id text not null,
    expires_on text,
    replaces text,
    added_by text not null,
    added_at bigint not null,
    primary key (org_id, document_id),
    unique (org_id, attachment_id),
    unique (org_id, replaces),
    unique (org_id, worker_id, type_key, document_id),
    check (replaces <> document_id),
    foreign key (org_id, worker_id) references works.workers (org_id, worker_id),
    foreign key (org_id, type_key) references works.document_types (org_id, type_key),
    foreign key (org_id, attachment_id) references works.attachments (org_id, attachment_id),
    foreign key (org_id, worker_id, type_key, replaces) references works.worker_documents (org_id, worker_id, type_key, document_id)
);

create unique index if not exists worker_documents_first
    on works.worker_documents (org_id, worker_id, type_key) where replaces is null;

create table if not exists works.required_documents (
    org_id text not null references works.orgs (org_id),
    job_id text not null,
    title text not null default '',
    type_key text not null,
    primary key (org_id, job_id, title, type_key),
    foreign key (org_id, job_id) references works.jobs (org_id, job_id),
    foreign key (org_id, type_key) references works.document_types (org_id, type_key)
)
