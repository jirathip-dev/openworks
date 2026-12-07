alter table if exists works.worker_documents alter column attachment_id drop not null;

alter table works.worker_documents add column if not exists link text;

alter table works.worker_documents add column if not exists source_id text;

alter table works.worker_documents
    drop constraint if exists worker_documents_file_or_link,
    add constraint worker_documents_file_or_link check ((attachment_id is null) <> (link is null));

create unique index if not exists worker_documents_source on works.worker_documents (org_id, source_id)
