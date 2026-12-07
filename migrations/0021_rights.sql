create table if not exists works.team_rights (
    org_id text not null,
    team_id text not null,
    right_key text not null,
    primary key (org_id, team_id, right_key),
    foreign key (org_id, team_id) references works.teams (org_id, team_id)
);

create table if not exists works.member_rights (
    org_id text not null,
    email text not null,
    right_key text not null,
    primary key (org_id, email, right_key),
    foreign key (org_id, email) references works.members (org_id, email) on delete cascade
);

alter table works.approvals add column if not exists project_id text
