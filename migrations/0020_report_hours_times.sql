alter table works.report_hours add column if not exists starts text;

alter table works.report_hours add column if not exists ends text;

alter table works.report_hours add column if not exists break_minutes bigint not null default 0;

alter table works.report_hours
    drop constraint if exists report_hours_times,
    add constraint report_hours_times check (
        (starts is null) = (ends is null)
        and (starts is not null or break_minutes = 0)
        and break_minutes >= 0
        and starts ~ '^([01][0-9]|2[0-3]):[0-5][0-9]$'
        and ends ~ '^([01][0-9]|2[0-3]):[0-5][0-9]$'
    )
