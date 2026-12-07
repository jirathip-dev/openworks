#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

#[expect(dead_code, reason = "a report keeps no job")]
mod kept;
mod memory;
mod report_store;
mod table;

use memory::{ok, send};
use openworks::{Openworks, Response};
use openworks_core::Value;
use report_store::{Store, plain};
use table::text;

type TestHost = memory::TestHost<Store>;

macro_rules! app {
    ($host:ident, $post:ident) => {
        let $host = TestHost::default();
        let openworks = Openworks::new(&$host).build().unwrap();
        let $post = |path: &str, who: &str, body: &str| send(&openworks, path, who, &read(&$host, path, body));
    };
}

fn read(host: &TestHost, path: &str, body: &str) -> String {
    let (line, rest) = body.split_once('\n').unwrap_or((body, ""));
    if !path.starts_with("/daily-reports/set-") || line.contains('\t') {
        return body.to_owned();
    }
    let store = host.store();
    let version = store
        .reports
        .iter()
        .find(|r| r[1] == text(line.trim()))
        .map_or(1, |r| match r[5] {
            Value::Int(version) => version,
            _ => 1,
        });
    format!("{}\t{version}\n{rest}", line.trim())
}

fn report(id: &str, day: &str, number: u8, version: u8) -> String {
    format!(
        r#"{{"id":"{id}","job_id":"j1","day":"{day}","number":"R-2023-{number}","version":{version},"plan_note":"","ext":{{}}}}"#
    )
}

fn refused(post: impl Fn(&str, &str, &str) -> Response, cases: &[(&str, &str, &str, u16)]) {
    for (path, who, body, status) in cases {
        assert_eq!(post(path, who, body).status, *status, "{path} as {who}: {body}");
    }
}

fn kinds(post: impl Fn(&str, &str, &str) -> Response) {
    ok(post("/projects/hour-kind-save", "owner", "regular\nRegular\n1"));
    ok(post("/projects/hour-kind-save", "owner", "overtime\nOvertime\n2"));
}

fn reported(post: impl Fn(&str, &str, &str) -> Response) -> String {
    kinds(&post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let hours = format!("{id}\nada\tt1\tregular\t800");
    ok(post("/daily-reports/set-hours", "owner", &hours));
    id
}

#[test]
fn the_company_keeps_its_own_kinds_of_hour() {
    app!(host, post);

    kinds(post);
    assert_eq!(
        ok(post("/projects/hour-kind-save", "owner", "regular\nNormal\n3")),
        "regular"
    );
    assert_eq!(
        ok(post("/projects/hour-kinds", "viewer", "")),
        concat!(
            r#"[{"id":"overtime","name":"Overtime","sort":2,"ext":{}},"#,
            r#"{"id":"regular","name":"Normal","sort":3,"ext":{}}]"#
        )
    );
    refused(
        post,
        &[
            ("/projects/hour-kind-save", "owner", "night shift\nNight\n", 400),
            ("/projects/hour-kind-save", "owner", "night\n\n", 400),
            ("/projects/hour-kind-save", "owner", "night\nNight\n-1", 400),
            ("/projects/hour-kind-save", "manager", "night\nNight\n", 403),
        ],
    );
    assert_eq!(host.store().kinds.len(), 2);
    assert_eq!(host.store().trail.events.len(), 3);
}

#[test]
fn a_job_has_one_numbered_report_a_day() {
    app!(host, post);

    let tuesday = ok(post("/daily-reports/save", "member", "j1\n2026-01-06"));
    let monday = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    assert_eq!(ok(post("/daily-reports/save", "owner", "j1\n2026-01-06")), tuesday);
    let listed = format!(
        "[{},{}]",
        report(&monday, "2026-01-05", 2, 1),
        report(&tuesday, "2026-01-06", 1, 1)
    );
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), listed);

    refused(
        post,
        &[
            ("/daily-reports/save", "owner", "jp\n2026-01-05", 400),
            ("/daily-reports/save", "owner", "j1\n5 Jan", 400),
            ("/daily-reports/save", "owner", "nojob\n2026-01-05", 404),
            ("/daily-reports/save", "other", "j1\n2026-01-05", 404),
            ("/daily-reports/save", "viewer", "j1\n2026-01-07", 403),
            ("/daily-reports/list", "other", "j1", 404),
        ],
    );
    assert_eq!(host.store().reports.len(), 2);
}

#[test]
fn a_report_holds_hours_per_worker_task_and_kind_and_each_edit_is_a_new_version() {
    app!(host, post);
    kinds(post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let hours = format!("{id}\nada\tt1\tregular\t800\nada\tt1\tovertime\t150\nbo\tt2\tregular\t400");
    assert_eq!(ok(post("/daily-reports/set-hours", "member", &hours)), id);
    assert_eq!(
        ok(post("/daily-reports/hours", "viewer", &id)),
        concat!(
            r#"[{"id":"ada","task_id":"t1","kind":"overtime","hours":150,"starts":null,"ends":null,"break_minutes":0,"ext":{}},"#,
            r#"{"id":"ada","task_id":"t1","kind":"regular","hours":800,"starts":null,"ends":null,"break_minutes":0,"ext":{}},"#,
            r#"{"id":"bo","task_id":"t2","kind":"regular","hours":400,"starts":null,"ends":null,"break_minutes":0,"ext":{}}]"#
        )
    );
    assert_eq!(ok(post("/daily-reports/set-hours", "owner", &hours)), id);
    assert_eq!(host.store().hours.len(), 3);
    let listed = ok(post("/daily-reports/list", "viewer", "j1"));
    assert_eq!(listed, format!("[{}]", report(&id, "2026-01-05", 1, 3)));

    assert_eq!(host.store().trail.events.len(), 5);
}

#[test]
fn hours_name_a_known_worker_a_task_of_the_job_a_kind_and_more_than_none() {
    app!(host, post);
    let id = reported(post);

    for (who, lines, status) in [
        ("owner", "nobody\tt1\tregular\t800", 404),
        ("owner", "ada\tt9\tregular\t800", 400),
        ("owner", "ada\tt1\tnight\t800", 404),
        ("owner", "ada\tt1\tregular\t0", 400),
        ("owner", "ada\tt1\tregular\t7.5", 400),
        ("owner", "ada\tt1\tregular", 400),
        ("owner", "ada\tt1\tregular\t1\nada\tt1\tregular\t2", 400),
        ("viewer", "ada\tt1\tregular\t800", 403),
        ("other", "ada\tt1\tregular\t800", 404),
    ] {
        let answered = post("/daily-reports/set-hours", who, &format!("{id}\n{lines}"));
        assert_eq!(answered.status, status, "{who}: {lines}: {}", answered.body);
    }
    assert_eq!(
        post("/daily-reports/set-hours", "owner", "nothing\nada\tt1\tregular\t1").status,
        404
    );
    assert_eq!(post("/daily-reports/hours", "other", &id).status, 404);
    assert_eq!(host.store().hours.len(), 1);
    assert_eq!(host.store().hours[0][5], Value::Int(800));
    assert_eq!(host.store().reports[0][5], Value::Int(2));
}

#[test]
fn hours_are_worked_out_from_a_start_an_end_and_a_break_past_midnight_too_or_typed() {
    app!(host, post);
    kinds(post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let set = |lines: &str| post("/daily-reports/set-hours", "member", &format!("{id}\n{lines}"));

    let lines = [
        "ada\tt1\tregular\t\t07:00\t15:00",
        "ada\tt2\tregular\t\t22:00\t06:30\t30",
        "bo\tt1\tregular\t750\t07:00\t15:00\t30",
        "bo\tt2\tovertime\t125",
    ];
    assert_eq!(ok(set(&lines.join("\n"))), id);
    assert_eq!(
        ok(post("/daily-reports/hours", "viewer", &id)),
        concat!(
            r#"[{"id":"ada","task_id":"t1","kind":"regular","hours":800,"starts":"07:00","ends":"15:00","break_minutes":0,"ext":{}},"#,
            r#"{"id":"ada","task_id":"t2","kind":"regular","hours":800,"starts":"22:00","ends":"06:30","break_minutes":30,"ext":{}},"#,
            r#"{"id":"bo","task_id":"t1","kind":"regular","hours":750,"starts":"07:00","ends":"15:00","break_minutes":30,"ext":{}},"#,
            r#"{"id":"bo","task_id":"t2","kind":"overtime","hours":125,"starts":null,"ends":null,"break_minutes":0,"ext":{}}]"#
        )
    );

    let disagree = set("ada\tt1\tregular\t800\t07:00\t15:00\t30");
    assert_eq!(
        disagree.body,
        "invalid: typed hours 8.00 disagree with 07:00 to 15:00 less a 30 minute break, 7.50"
    );
    for lines in [
        "ada\tt1\tregular\t\t07:00",
        "ada\tt1\tregular\t\t\t15:00",
        "ada\tt1\tregular\t\t\t\t30",
        "ada\tt1\tregular\t800\t\t\t30",
        "ada\tt1\tregular\t\t7:00\t15:00",
        "ada\tt1\tregular\t\t07:00\t24:00",
        "ada\tt1\tregular\t\t07:00\t07:00",
        "ada\tt1\tregular\t\t07:00\t08:00\t60",
        "ada\tt1\tregular\t\t07:00\t08:00\t-5",
        "ada\tt1\tregular\t\t07:00\t08:00\t0\textra",
        "ada\tt1\tregular\t",
    ] {
        let answered = set(lines);
        assert_eq!(answered.status, 400, "{lines}: {}", answered.body);
    }
    assert_eq!(host.store().hours.len(), 4);
}

#[test]
fn the_same_worker_on_overlapping_times_on_two_jobs_saves() {
    app!(host, post);
    kinds(post);
    let first = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let second = ok(post("/daily-reports/save", "owner", "j2\n2026-01-05"));

    let on_first = format!("{first}\nada\tt1\tregular\t\t07:00\t15:00");
    let on_second = format!("{second}\nada\tt9\tregular\t\t14:00\t18:00");
    assert_eq!(ok(post("/daily-reports/set-hours", "owner", &on_first)), first);
    assert_eq!(ok(post("/daily-reports/set-hours", "owner", &on_second)), second);
    assert_eq!(host.store().hours.len(), 2);
}

#[test]
fn a_report_declares_progress_per_task() {
    app!(host, post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let set = |lines: &str| post("/daily-reports/set-progress", "member", &format!("{id}\n{lines}"));
    assert_eq!(ok(set("t1\t40\nt2\t100")), id);
    assert_eq!(ok(set("t1\t55")), id);
    let progress = ok(post("/daily-reports/progress", "viewer", &id));
    assert_eq!(progress, r#"[{"id":"t1","percent":55,"ext":{}}]"#);

    let (p, line) = ("/daily-reports/set-progress", |line: &str| format!("{id}\n{line}"));
    refused(
        post,
        &[
            (p, "owner", &line("t1\t101"), 400),
            (p, "owner", &line("t1\t-5"), 400),
            (p, "owner", &line("t9\t10"), 400),
            (p, "owner", &line("t7\t10"), 404),
            (p, "owner", &line("t1\t10\nt1\t20"), 400),
            (p, "viewer", &line("t1\t10"), 403),
        ],
    );
    ok(post("/daily-reports/delete", "owner", &id));
    assert_eq!(post(p, "owner", &line("t1\t60")).status, 404);
    assert_eq!(host.store().progress.len(), 1);
    assert_eq!(host.store().reports[0][5], Value::Int(4));
}

#[test]
fn a_job_s_hours_add_up_by_day_and_kind_without_deleted_reports() {
    app!(_host, post);
    kinds(post);
    let mut ids = Vec::new();
    for (day, hours) in [
        (
            "2026-01-06",
            "ada\tt1\tregular\t800\nbo\tt2\tregular\t400\nbo\tt2\tovertime\t200",
        ),
        ("2026-01-05", "ada\tt1\tregular\t700"),
        ("2026-01-07", "ada\tt1\tregular\t500"),
    ] {
        let id = ok(post("/daily-reports/save", "owner", &format!("j1\n{day}")));
        ok(post("/daily-reports/set-hours", "owner", &format!("{id}\n{hours}")));
        ids.push(id);
    }
    ok(post("/daily-reports/delete", "manager", &ids[2]));

    let row = |id: &str, day: &str, kind: &str, hours: u16| {
        format!(r#"{{"id":"{id}","day":"{day}","kind":"{kind}","hours":{hours},"ext":{{}}}}"#)
    };
    let expected = [
        row(&ids[1], "2026-01-05", "regular", 700),
        row(&ids[0], "2026-01-06", "overtime", 200),
        row(&ids[0], "2026-01-06", "regular", 1200),
    ];
    let summed = ok(post("/daily-reports/hours-by-day", "viewer", "j1"));
    assert_eq!(summed, format!("[{}]", expected.join(",")));
    assert_eq!(post("/daily-reports/hours-by-day", "other", "j1").status, 404);
}

fn operations(host: &TestHost, id: &str) -> Vec<String> {
    let store = host.store();
    let kept = store.versions.0.iter().filter(|row| row[2] == text(id));
    kept.map(|row| plain(&row[5])).collect()
}

#[test]
fn a_report_of_any_age_stays_editable_and_every_save_is_a_version() {
    app!(host, post);
    kinds(post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2023-03-01"));
    for (who, hours) in [("owner", 800), ("member", 700), ("manager", 600), ("member", 500)] {
        let saved = post(
            "/daily-reports/set-hours",
            who,
            &format!("{id}\nada\tt1\tregular\t{hours}"),
        );
        assert_eq!(saved.body, id, "{who} saves {hours}");
    }
    assert_eq!(host.store().hours[0][5], Value::Int(500));
    let listed = format!("[{}]", report(&id, "2023-03-01", 1, 5));
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), listed);
    let save = "daily_reports.set-hours";
    assert_eq!(operations(&host, &id), ["daily_reports.save", save, save, save, save]);
    let one = format!("{id}\nada\tt1\tregular\t1");
    refused(
        post,
        &[
            ("/daily-reports/set-hours", "viewer", &one, 403),
            ("/daily-reports/set-hours", "other", &one, 404),
        ],
    );
    assert_eq!(host.store().reports[0][5], Value::Int(5));
}

fn hidden_while_deleted(post: impl Fn(&str, &str, &str) -> Response, id: &str) {
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), "[]");
    assert_eq!(ok(post("/daily-reports/hours-by-day", "viewer", "j1")), "[]");
    let again = post("/daily-reports/save", "owner", "j1\n2026-01-05").body;
    let deleted = format!("invalid: report {id} of 2026-01-05 is deleted; restore it");
    assert_eq!(again, deleted);
    refused(
        post,
        &[
            ("/daily-reports/delete", "owner", id, 404),
            ("/daily-reports/hours", "owner", id, 404),
            ("/daily-reports/print", "owner", id, 404),
            ("/daily-reports/plan", "viewer", id, 404),
            ("/daily-reports/set-issues", "owner", &format!("{id}\nLate"), 404),
            ("/daily-reports/restore", "viewer", id, 403),
            ("/daily-reports/restore", "other", id, 404),
        ],
    );
}

#[test]
fn a_deleted_report_leaves_lists_and_sums_and_is_restored_with_its_details_and_versions() {
    app!(host, post);
    let id = reported(post);
    for (path, lines) in [("set-issues", "Gate locked"), ("set-plan", "Crane\nt1")] {
        let body = format!("{id}\n{lines}");
        ok(post(&format!("/daily-reports/{path}"), "owner", &body));
    }
    let planned = ok(post("/daily-reports/plan", "viewer", &id));
    let listed =
        format!("[{}]", report(&id, "2026-01-05", 1, 4)).replace(r#""plan_note":"""#, r#""plan_note":"Crane""#);
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), listed);

    refused(
        post,
        &[
            ("/daily-reports/delete", "viewer", &id, 403),
            ("/daily-reports/delete", "other", &id, 404),
            ("/daily-reports/delete", "owner", "nothing", 404),
        ],
    );
    assert_eq!(ok(post("/daily-reports/delete", "member", &id)), id);
    hidden_while_deleted(post, &id);

    assert_eq!(ok(post("/daily-reports/restore", "member", &id)), id);
    let restored =
        format!("[{}]", report(&id, "2026-01-05", 1, 6)).replace(r#""plan_note":"""#, r#""plan_note":"Crane""#);
    assert_eq!(ok(post("/daily-reports/list", "viewer", "j1")), restored);
    let live = post("/daily-reports/restore", "owner", &id).body;
    assert_eq!(live, format!("invalid: report {id} is not deleted"));
    let issues = ok(post("/daily-reports/issues", "viewer", &id));
    assert_eq!(issues, r#"[{"id":"1","body":"Gate locked","ext":{}}]"#);
    assert_eq!(ok(post("/daily-reports/plan", "viewer", &id)), planned);
    assert_eq!(host.store().hours.len(), 1);
    assert_eq!(
        operations(&host, &id),
        [
            "daily_reports.save",
            "daily_reports.set-hours",
            "daily_reports.set-issues",
            "daily_reports.set-plan",
            "daily_reports.delete",
            "daily_reports.restore",
        ]
    );
    assert_eq!(ok(post("/daily-reports/save", "owner", "j1\n2026-01-05")), id);
}

fn sample(post: impl Fn(&str, &str, &str) -> Response) -> String {
    kinds(&post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    for (path, lines) in [
        (
            "set-hours",
            "bo\tt2\tregular\t400\nada\tt1\tovertime\t150\nada\tt1\tregular\t800\nada\tt2\tregular\t25",
        ),
        ("set-progress", "t2\t10\nt1\t55"),
        ("set-weather", "12:00\t17:30\train\n07:00\t12:00\tclear"),
        ("set-issues", "Gate locked\nNo access to the roof"),
        ("photo-add", "t1\nwall.jpg\nJPEG"),
    ] {
        let body = format!("{id}\n{lines}");
        ok(post(&format!("/daily-reports/{path}"), "owner", &body));
    }
    id
}

#[test]
fn a_report_prints_from_its_template_as_its_golden() {
    app!(_host, post);
    let id = sample(post);

    let printed = ok(post("/daily-reports/print", "viewer", &id));
    assert_eq!(printed, include_str!("goldens/daily_report.txt"));
    assert_eq!(post("/daily-reports/print", "other", &id).status, 404);
}

#[test]
fn a_photo_prints_with_each_of_its_marks_by_author_and_a_key_of_its_authors() {
    app!(host, post);
    let id = sample(post);
    let photo = host.store().photos[0][1].clone();
    let mark = |kind: &str, note: &str, person: &str, name: &str| {
        let mut row = vec![text("o1"), photo.clone(), text("m"), text(kind)];
        row.extend([Value::Int(0), Value::Int(0), Value::Null, Value::Null]);
        row.extend([text(note), text(person), text(name), Value::Int(1)]);
        row
    };
    host.store().marks = vec![
        mark("arrow", "", "ada", "Ada Silva"),
        mark("text", "valve V-12 weeping", "bo", "bo@o.test"),
        mark("ellipse", "", "ada", "Ada Silva"),
    ];

    let printed = ok(post("/daily-reports/print", "viewer", &id));
    assert!(
        printed.ends_with("Photos\nwall.jpg, 4 bytes\n   Arrow by Ada Silva\n   Note by bo@o.test: valve V-12 weeping\n   Circle by Ada Silva\n   Marked by: Ada Silva, bo@o.test\n"),
        "{printed}"
    );
}

#[test]
fn an_emptied_report_prints_as_its_golden() {
    app!(_host, post);
    let id = sample(post);
    for path in ["set-hours", "set-progress", "set-weather", "set-issues"] {
        ok(post(&format!("/daily-reports/{path}"), "owner", &id));
    }

    assert_eq!(
        ok(post("/daily-reports/print", "viewer", &id)),
        include_str!("goldens/daily_report_emptied.txt")
    );
}

#[test]
fn a_task_with_hours_reported_on_it_is_not_archived() {
    app!(host, post);
    let id = reported(post);

    let kept = post("/tasks/archive", "owner", "t1");
    assert_eq!(kept.body, "invalid: task t1 has hours reported on it");
    assert_eq!(ok(post("/tasks/archive", "owner", "t2")), "t2");
    ok(post("/daily-reports/set-hours", "owner", &id));
    assert_eq!(ok(post("/tasks/archive", "owner", "t1")), "t1");
    assert_eq!(host.store().archived, [text("t2"), text("t1")]);
}

#[test]
fn a_report_holds_weather_intervals_that_do_not_overlap() {
    app!(host, post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let set = |lines: &str| post("/daily-reports/set-weather", "member", &format!("{id}\n{lines}"));
    assert_eq!(ok(set("12:00\t17:30\train\n07:00\t12:00\tclear")), id);
    assert_eq!(
        ok(post("/daily-reports/weather", "viewer", &id)),
        concat!(
            r#"[{"id":"07:00","ends":"12:00","condition":"clear","ext":{}},"#,
            r#"{"id":"12:00","ends":"17:30","condition":"rain","ext":{}}]"#
        )
    );

    let (w, line) = ("/daily-reports/set-weather", |line: &str| format!("{id}\n{line}"));
    refused(
        post,
        &[
            (w, "owner", &line("07:00\t12:00\tclear\n11:00\t13:00\train"), 400),
            (w, "owner", &line("12:00\t07:00\tclear"), 400),
            (w, "owner", &line("07:00\t07:00\tclear"), 400),
            (w, "owner", &line("7:00\t12:00\tclear"), 400),
            (w, "owner", &line("07:00\t24:00\tclear"), 400),
            (w, "owner", &line("07:00\t12:00\t"), 400),
            (w, "viewer", &line("07:00\t12:00\tclear"), 403),
            (w, "other", &line("07:00\t12:00\tclear"), 404),
            ("/daily-reports/weather", "other", &id, 404),
        ],
    );
    ok(post("/daily-reports/delete", "owner", &id));
    assert_eq!(host.store().reports[0][5], Value::Int(3));
    assert_eq!(post(w, "owner", &line("")).status, 404);
    assert_eq!(host.store().weather.len(), 2);
    assert_eq!(host.store().reports[0][5], Value::Int(3));
    assert_eq!(host.store().trail.audits, 3);
    assert_eq!(host.store().trail.events.len(), 3);
}

#[test]
fn a_report_raises_issues_in_order_and_replaces_them_on_each_save() {
    app!(host, post);
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));

    let set = |lines: &str| post("/daily-reports/set-issues", "member", &format!("{id}\n{lines}"));
    assert_eq!(ok(set("Gate locked\nNo access to the roof")), id);
    assert_eq!(ok(set("No access to the roof\n\nScaffold missing")), id);
    assert_eq!(
        ok(post("/daily-reports/issues", "viewer", &id)),
        concat!(
            r#"[{"id":"1","body":"No access to the roof","ext":{}},"#,
            r#"{"id":"2","body":"Scaffold missing","ext":{}}]"#
        )
    );
    refused(
        post,
        &[
            ("/daily-reports/set-issues", "viewer", &format!("{id}\nLate"), 403),
            ("/daily-reports/set-issues", "other", &format!("{id}\nLate"), 404),
            ("/daily-reports/issues", "other", &id, 404),
        ],
    );
    ok(post("/daily-reports/delete", "owner", &id));
    assert_eq!(set("Late").status, 404);
    assert_eq!(host.store().issues.len(), 2);
    assert_eq!(host.store().trail.events.len(), 4);
}

#[test]
fn a_photo_of_a_task_is_stored_through_the_files_and_listed_without_its_content() {
    app!(host, post);
    let add = "/daily-reports/photo-add";
    let id = ok(post("/daily-reports/save", "owner", "j1\n2026-01-05"));
    let photo = |task: &str, rest: &str| format!("{id}\n{task}\n{rest}");

    let file = ok(post(add, "member", &photo("t1", "wall.jpg\nJPEG")));
    assert_eq!(
        host.files.0.lock().unwrap().get(&format!("o1/{file}")).cloned(),
        Some(b"JPEG".to_vec())
    );
    assert_eq!(
        ok(post("/daily-reports/photos", "viewer", &id)),
        format!(r#"[{{"id":"{file}","task_id":"t1","name":"wall.jpg","size":4,"ext":{{}}}}]"#)
    );
    assert_eq!(host.store().files[0][2], text(&format!("daily_reports/{id}")));

    refused(
        post,
        &[
            (add, "owner", &photo("t9", "x.jpg\nJPEG"), 400),
            (add, "owner", &photo("t7", "x.jpg\nJPEG"), 404),
            (add, "owner", &photo("t1", "x.jpg"), 400),
            (add, "owner", &photo("t1", "\nJPEG"), 400),
            (add, "viewer", &photo("t1", "x.jpg\nJPEG"), 403),
            (add, "other", &photo("t1", "x.jpg\nJPEG"), 404),
            ("/daily-reports/photos", "other", &id, 404),
        ],
    );
    ok(post("/daily-reports/delete", "owner", &id));
    assert_eq!(post(add, "owner", &photo("t1", "late.jpg\nJPEG")).status, 404);
    assert_eq!(host.store().photos.len(), 1);
    assert_eq!(host.files.0.lock().unwrap().len(), 1);
    assert_eq!(host.store().reports[0][5], Value::Int(3));
    assert_eq!(host.store().trail.events.len(), 3);
}

fn planned_report(post: impl Fn(&str, &str, &str) -> Response, day: &str) -> String {
    let id = ok(post("/daily-reports/save", "owner", &format!("j1\n{day}")));
    let plan = format!("{id}\nCrane booked 08:00 to 10:00.\nt2\tBoards arrive at gate B.\nt1");
    assert_eq!(ok(post("/daily-reports/set-plan", "member", &plan)), id);
    id
}

#[test]
fn a_report_plans_tasks_next_each_with_its_own_note_and_unticking_one_drops_it() {
    app!(host, post);
    let id = planned_report(post, "2026-01-05");

    assert_eq!(
        ok(post("/daily-reports/plan", "viewer", &id)),
        concat!(
            r#"[{"id":"t1","name":"Dig","starts":"2026-01-01","ends":"2026-01-03","planned":"3 days late","note":"","ext":{}},"#,
            r#"{"id":"t2","name":"Pour","starts":"2026-01-06","ends":"2026-01-07","planned":"Tomorrow","note":"Boards arrive at gate B.","ext":{}}]"#
        )
    );
    let listed = ok(post("/daily-reports/list", "viewer", "j1"));
    assert!(
        listed.contains(r#""plan_note":"Crane booked 08:00 to 10:00.""#),
        "{listed}"
    );

    let plan = |lines: &str| format!("{id}\n{lines}");
    ok(post(
        "/daily-reports/set-plan",
        "owner",
        &plan("Crane booked 08:00 to 10:00.\nt1"),
    ));
    ok(post(
        "/daily-reports/set-plan",
        "owner",
        &plan("Crane booked 08:00 to 10:00.\nt1\nt2"),
    ));
    assert_eq!(
        ok(post("/daily-reports/plan", "viewer", &id)),
        concat!(
            r#"[{"id":"t1","name":"Dig","starts":"2026-01-01","ends":"2026-01-03","planned":"3 days late","note":"","ext":{}},"#,
            r#"{"id":"t2","name":"Pour","starts":"2026-01-06","ends":"2026-01-07","planned":"Tomorrow","note":"","ext":{}}]"#
        )
    );

    refused(
        post,
        &[
            ("/daily-reports/set-plan", "owner", &plan("\nt9"), 400),
            ("/daily-reports/set-plan", "owner", &plan("\nt1\nt1\tagain"), 400),
            ("/daily-reports/set-plan", "viewer", &plan("\nt1"), 403),
            ("/daily-reports/set-plan", "other", &plan("\nt1"), 404),
            ("/daily-reports/plan", "other", &id, 404),
        ],
    );
    assert_eq!(host.store().plan.len(), 2);
}

#[test]
fn a_task_s_planned_day_counts_from_the_report_s_work_day() {
    app!(_host, post);
    let early = planned_report(post, "2026-01-02");
    let late = planned_report(post, "2026-01-09");

    let planned = |id: &str| {
        let plan = ok(post("/daily-reports/plan", "viewer", id));
        plan.split(r#""planned":""#)
            .skip(1)
            .map(|rest| rest.split('"').next().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(planned(&early), ["Under way", "In 4 days"]);
    assert_eq!(planned(&late), ["7 days late", "3 days late"]);
    let printed = ok(post("/daily-reports/print", "viewer", &early));
    assert!(
        printed.contains("Dig | Under way | -\nPour | In 4 days | Boards arrive at gate B.\n"),
        "{printed}"
    );
}

#[test]
fn a_planned_report_prints_its_plan_as_a_table_with_its_note_under_it_as_its_golden() {
    app!(_host, post);
    let id = sample(post);
    let plan = |lines: &str| format!("{id}\nCrane booked 08:00 to 10:00.{lines}");
    ok(post(
        "/daily-reports/set-plan",
        "owner",
        &plan("\nt2\tBoards arrive at gate B.\nt1"),
    ));

    assert_eq!(
        ok(post("/daily-reports/print", "viewer", &id)),
        include_str!("goldens/daily_report_planned.txt")
    );
    ok(post("/daily-reports/set-plan", "owner", &plan("")));
    let noted = ok(post("/daily-reports/print", "viewer", &id));
    assert!(
        noted.ends_with("\nTomorrow plan\nActivity | Planned | Notes\nNote: Crane booked 08:00 to 10:00.\n"),
        "{noted}"
    );
    ok(post("/daily-reports/set-plan", "owner", &id));
    let golden = include_str!("goldens/daily_report.txt").replace("Version 6", "Version 9");
    assert_eq!(ok(post("/daily-reports/print", "viewer", &id)), golden);
}

#[test]
fn the_print_template_uses_exactly_the_fields_its_contract_names() {
    let contract = include_str!("../../../contract/prints/daily_report.json");
    let template = include_str!("../../../templates/daily_report.txt");
    let mut used: Vec<&str> = template
        .split("{{")
        .skip(1)
        .filter_map(|tag| tag.split_once("}}"))
        .map(|(tag, _)| tag.trim_start_matches(['#', '/']))
        .collect();
    used.sort_unstable();
    used.dedup();
    let mut named: Vec<&str> = contract
        .split('[')
        .skip(1)
        .filter_map(|list| list.split_once(']'))
        .flat_map(|(list, _)| list.split(',').map(|name| name.trim().trim_matches('"')))
        .collect();
    named.sort_unstable();
    named.dedup();
    assert_eq!(used, named);
}

#[test]
fn a_rollback_puts_back_the_plan_and_its_notes_of_that_version() {
    app!(host, post);
    let id = planned_report(post, "2026-01-05");
    let before = ok(post("/daily-reports/plan", "viewer", &id));
    ok(post("/daily-reports/set-plan", "owner", &format!("{id}\n\nt1\tOther")));
    let version = int_version(&host, &id);
    ok(post("/daily-reports/rollback", "owner", &format!("{id}\t{version}\n2")));

    assert_eq!(ok(post("/daily-reports/plan", "viewer", &id)), before);
    let listed = ok(post("/daily-reports/list", "viewer", "j1"));
    assert!(
        listed.contains(r#""plan_note":"Crane booked 08:00 to 10:00.""#),
        "{listed}"
    );
}

fn int_version(host: &TestHost, id: &str) -> i64 {
    match host.store().reports.iter().find(|r| r[1] == text(id)).unwrap()[5] {
        Value::Int(version) => version,
        _ => 0,
    }
}
