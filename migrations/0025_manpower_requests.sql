create table if not exists works.manpower_requests (
    org_id text not null references works.orgs (org_id),
    request_id text not null,
    job_id text not null,
    status text not null check (status in ('draft', 'submitted', 'approved', 'declined', 'withdrawn')),
    note text not null,
    asked_by text not null,
    asked_at bigint not null,
    primary key (org_id, request_id),
    foreign key (org_id, job_id) references works.jobs (org_id, job_id)
);

create table if not exists works.manpower_request_days (
    org_id text not null,
    request_id text not null,
    day text not null,
    primary key (org_id, request_id, day),
    foreign key (org_id, request_id) references works.manpower_requests (org_id, request_id)
);

create table if not exists works.manpower_request_lines (
    org_id text not null,
    line_id text not null,
    request_id text not null,
    sort bigint not null check (sort > 0),
    title text not null check (title <> ''),
    heads bigint not null check (heads between 1 and 99),
    hours bigint not null check (hours between 1 and 2400),
    worker_id text,
    primary key (org_id, line_id),
    unique (org_id, request_id, sort),
    check (worker_id is null or heads = 1),
    foreign key (org_id, request_id) references works.manpower_requests (org_id, request_id),
    foreign key (org_id, worker_id) references works.workers (org_id, worker_id)
);

create table if not exists works.manpower_request_seats (
    org_id text not null,
    seat_id text not null,
    line_id text not null,
    primary key (org_id, seat_id),
    foreign key (org_id, seat_id) references works.seats (org_id, seat_id),
    foreign key (org_id, line_id) references works.manpower_request_lines (org_id, line_id)
)
