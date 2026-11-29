create extension if not exists btree_gist;

alter table works.report_weather
    drop constraint if exists report_weather_clock,
    add constraint report_weather_clock check (
        starts ~ '^([01][0-9]|2[0-3]):[0-5][0-9]$' and ends ~ '^([01][0-9]|2[0-3]):[0-5][0-9]$'
    );

alter table works.report_weather
    drop constraint if exists report_weather_apart,
    add constraint report_weather_apart exclude using gist (
        org_id with =,
        report_id with =,
        int4range(replace(starts, ':', '')::integer, replace(ends, ':', '')::integer) with &&
    )
