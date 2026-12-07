#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

mod inspecting;
mod memory;
mod table;

use inspecting::Store;
use memory::{ok, send};
use openworks::{Openworks, Refused};
use openworks_core::{
    Answer, Answered, Checklist, Finding, INSPECTION_REPORT, Inspecting, Item, ItemKind, Pack, Print, Shape, Takes,
    Value,
};
use table::text;

type TestHost = memory::TestHost<Store>;

const WALK: &str = "\nWeekly walk\nfence\tpass_fail\tFence closed\tWalk the whole line\ndepth\tnumber\tDepth, m\t\ngate\tphoto\tPhoto from the gate\t";

const LOOP: Checklist = Checklist {
    key: "test.loop",
    name: "Loop",
    version: 3,
    items: &[Item {
        key: "level",
        kind: "test.level",
        label: "Level",
        guidance: "",
    }],
};

fn level(answered: &Answered) -> Finding {
    match answered.answer {
        Answer::Number(n) if n > 10.0 => Finding::Refused("a level is 10 at most".to_owned()),
        Answer::Number(n) if n > 5.0 => Finding::Flagged("high level".to_owned()),
        _ => Finding::Fine,
    }
}

fn pack() -> Pack {
    Pack {
        inspecting: Inspecting {
            kinds: vec![ItemKind {
                key: "test.level",
                takes: Takes::Number,
            }],
            checklists: vec![LOOP],
            checks: vec![level],
        },
        prints: vec![Print {
            key: "test.every",
            record: "inspections",
            template: EVERY,
        }],
        ..Pack::default()
    }
}

const EVERY: &str = "#set document(title: data.number)\n#data.number #data.status #data.template #data.template_version #data.site #data.address #data.job #data.inspector #data.started #data.flagged\n#for item in data.items [#item.line #item.label #item.guidance #item.kind #item.answer #for note in item.notes [#note.note] #for flag in item.flags [#flag.flag] #for photo in item.photos [#photo.photo]]\n#for signed in data.signed [#signed.at #signed.signature]";

fn attach(openworks: &Openworks<&TestHost>, who: &str, name: &str) -> String {
    ok(send(
        openworks,
        "/files/attach",
        who,
        &format!("inspections\n{name}\nIMAGE {name}"),
    ))
}

fn items(openworks: &Openworks<&TestHost>, id: &str) -> String {
    ok(send(openworks, "/inspections/items", "viewer", id))
}

#[test]
fn a_template_lists_with_its_items_and_version_beside_the_packs_checklists_which_are_not_saved_over() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();

    let id = ok(send(&openworks, "/inspection-templates/save", "owner", WALK));
    ok(send(
        &openworks,
        "/inspection-templates/save",
        "owner",
        &format!("{id}\nWeekly walk\nfence\tpass_fail\tFence closed\t"),
    ));

    assert_eq!(
        ok(send(&openworks, "/inspection-templates/list", "viewer", "")),
        format!(
            r#"[{{"id":"{id}","name":"Weekly walk","version":2,"origin":"org","items":"fence\u0009pass_fail\u0009Fence closed\u0009","ext":{{}}}},{{"id":"test.loop","name":"Loop","version":3,"origin":"pack","items":"level\u0009test.level\u0009Level\u0009","ext":{{}}}}]"#
        )
    );
    for (who, body, status, said) in [
        (
            "owner",
            "test.loop\nMine\na\ttext\tA\t",
            400,
            "invalid: test.loop is a pack's checklist and is not saved here",
        ),
        ("owner", "\nWalk\na\tcolour\tA\t", 400, "invalid: no item kind colour"),
        (
            "owner",
            "\nWalk\na\ttext\tA\t\na\ttext\tB\t",
            400,
            "invalid: item a is named twice",
        ),
        (
            "owner",
            "\nWalk\na\ttext\t\t",
            400,
            "invalid: an item is key, kind, label and guidance, tab-separated: a\ttext",
        ),
        ("owner", "\nWalk", 400, "invalid: a template has an item at least"),
        ("owner", "\n\na\ttext\tA", 400, "invalid: a name is needed"),
        ("manager", WALK, 403, "needs settings"),
    ] {
        let answered = send(&openworks, "/inspection-templates/save", who, body);
        assert_eq!((answered.status, answered.body.as_str()), (status, said), "{body}");
    }
    assert_eq!(host.store().templates.len(), 1);
    assert_eq!(host.store().trail.audits, 2);
    assert_eq!(host.store().trail.events.len(), 2);
}

#[test]
fn a_pack_kind_or_checklist_whose_key_is_held_already_is_refused_at_build() {
    let host = TestHost::default();
    let mut taken = pack();
    taken.inspecting.kinds.push(ItemKind {
        key: "number",
        takes: Takes::Text,
    });
    assert!(matches!(Openworks::new(&host).pack(taken).build(), Err(Refused::DuplicateKey(key)) if key == "number"));
    assert!(matches!(
        Openworks::new(&host).pack(pack()).pack(Pack { inspecting: Inspecting { checklists: vec![LOOP], ..Inspecting::default() }, ..Pack::default() }).build(),
        Err(Refused::DuplicateKey(key)) if key == "test.loop"
    ));
}

#[test]
fn editing_a_template_after_a_start_changes_no_started_inspection_and_the_next_start_takes_the_new_version() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let template = ok(send(&openworks, "/inspection-templates/save", "owner", WALK));
    let first = ok(send(
        &openworks,
        "/inspections/start",
        "ines",
        &format!("site\ns1\n{template}"),
    ));

    ok(send(
        &openworks,
        "/inspection-templates/save",
        "owner",
        &format!("{template}\nMonthly walk\nroof\ttext\tRoof\t"),
    ));
    let second = ok(send(
        &openworks,
        "/inspections/start",
        "ines",
        &format!("job\nj1\n{template}"),
    ));

    assert_eq!(
        items(&openworks, &first),
        r#"[{"id":"fence","line":1,"kind":"pass_fail","label":"Fence closed","guidance":"Walk the whole line","answer":"","note":"","flag":"","photos":0,"ext":{}},{"id":"depth","line":2,"kind":"number","label":"Depth, m","guidance":"","answer":"","note":"","flag":"","photos":0,"ext":{}},{"id":"gate","line":3,"kind":"photo","label":"Photo from the gate","guidance":"","answer":"","note":"","flag":"","photos":0,"ext":{}}]"#
    );
    assert_eq!(
        items(&openworks, &second),
        r#"[{"id":"roof","line":1,"kind":"text","label":"Roof","guidance":"","answer":"","note":"","flag":"","photos":0,"ext":{}}]"#
    );
    assert_eq!(
        ok(send(&openworks, "/inspections/get", "viewer", &first)),
        format!(
            r#"[{{"id":"{first}","number":"INS-2023-1","site_id":"s1","job_id":null,"template_key":"{template}","template_name":"Weekly walk","template_version":1,"inspector":"ines","status":"started","started_at":1700000000000,"finished_at":null,"signature":null,"version":1,"ext":{{}}}}]"#
        )
    );
    let listed = ok(send(&openworks, "/inspections/list", "viewer", "job\nj1"));
    assert!(listed.starts_with(&format!(r#"[{{"id":"{second}","number":"INS-2023-2","site_id":null,"job_id":"j1","template_key":"{template}","template_name":"Monthly walk","template_version":2,"#)), "{listed}");
    for (body, status) in [
        ("yard\ns1\nt", 400),
        ("site\ns9\nt", 404),
        ("site\ns1\nnone", 400),
        ("job\nj9\nt", 404),
    ] {
        let body = body.replace("\nt", &format!("\n{template}"));
        assert_eq!(
            send(&openworks, "/inspections/start", "ines", &body).status,
            status,
            "{body}"
        );
    }
}

#[test]
fn each_item_takes_an_answer_a_note_and_photos_and_each_write_leaves_one_audit_row_and_one_event() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let id = started_walk(&openworks);
    let before = host.store().trail.audits;

    assert_eq!(
        ok(send(
            &openworks,
            "/inspections/answer",
            "ines",
            &format!("{id}\nfence\nfail\nChain missing at the gate")
        )),
        ""
    );
    assert_eq!(
        ok(send(
            &openworks,
            "/inspections/answer",
            "ines",
            &format!("{id}\ndepth\n1.25\n")
        )),
        ""
    );
    let photo = ok(send(
        &openworks,
        "/inspections/photo-add",
        "ines",
        &format!("{id}\ngate\ngate.jpg\nIMAGE gate"),
    ));
    assert_eq!(
        items(&openworks, &id),
        r#"[{"id":"fence","line":1,"kind":"pass_fail","label":"Fence closed","guidance":"Walk the whole line","answer":"fail","note":"Chain missing at the gate","flag":"","photos":0,"ext":{}},{"id":"depth","line":2,"kind":"number","label":"Depth, m","guidance":"","answer":"1.25","note":"","flag":"","photos":0,"ext":{}},{"id":"gate","line":3,"kind":"photo","label":"Photo from the gate","guidance":"","answer":"","note":"","flag":"","photos":1,"ext":{}}]"#
    );
    assert_eq!(
        ok(send(&openworks, "/inspections/photos", "viewer", &id)),
        format!(r#"[{{"id":"{photo}","item_key":"gate","name":"gate.jpg","size":10,"ext":{{}}}}]"#)
    );
    assert_eq!(host.files.0.lock().unwrap()[&format!("o1/{photo}")], b"IMAGE gate");
    let store = host.store();
    assert_eq!(store.trail.audits - before, 3);
    let kinds: Vec<_> = store
        .trail
        .events
        .iter()
        .skip(2)
        .map(|(kind, _)| kind.clone())
        .collect();
    assert_eq!(
        kinds,
        [
            text("inspections.answer"),
            text("inspections.answer"),
            text("inspections.photo-add")
        ]
    );
    assert_eq!(store.inspections[0][13], openworks_core::Value::Int(4));
}

#[test]
fn an_answer_that_does_not_fit_its_item_is_refused() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let id = started_walk(&openworks);
    let audits = host.store().trail.audits;

    for (body, said) in [
        (
            "fence\nmaybe\n",
            "invalid: the answer is one of pass, fail, na, not maybe",
        ),
        ("depth\n1,5\n", "invalid: not a plain decimal number: 1,5"),
        ("depth\n1e3\n", "invalid: not a plain decimal number: 1e3"),
        ("gate\nyes\n", "invalid: a photo item is answered with a photo"),
        ("roof\nok\n", &format!("invalid: inspection {id} has no item roof")),
    ] {
        let answered = send(&openworks, "/inspections/answer", "ines", &format!("{id}\n{body}"));
        assert_eq!((answered.status, answered.body.as_str()), (400, said), "{body}");
    }
    assert_eq!(
        send(
            &openworks,
            "/inspections/answer",
            "viewer",
            &format!("{id}\ndepth\n2\n")
        )
        .status,
        403
    );
    assert_eq!(host.store().trail.audits, audits);
    assert!(host.store().items.iter().all(|item| item[7] == text("")));
}

fn started_walk(openworks: &Openworks<&TestHost>) -> String {
    let template = ok(send(openworks, "/inspection-templates/save", "owner", WALK));
    ok(send(
        openworks,
        "/inspections/start",
        "ines",
        &format!("site\ns1\n{template}"),
    ))
}

fn answered_walk(openworks: &Openworks<&TestHost>) -> String {
    let id = started_walk(openworks);
    ok(send(
        openworks,
        "/inspections/answer",
        "ines",
        &format!("{id}\nfence\npass\nAll closed"),
    ));
    ok(send(
        openworks,
        "/inspections/answer",
        "ines",
        &format!("{id}\ndepth\n1.25\n"),
    ));
    id
}

#[test]
fn an_inspection_is_finished_by_its_inspector_with_a_signature_once_every_item_is_answered() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let id = answered_walk(&openworks);
    let signature = attach(&openworks, "ines", "sign.png");

    let early = send(&openworks, "/inspections/finish", "ines", &format!("{id}\n{signature}"));
    assert_eq!(
        (early.status, early.body.as_str()),
        (400, "invalid: item Photo from the gate is not answered")
    );
    ok(send(
        &openworks,
        "/inspections/photo-add",
        "ines",
        &format!("{id}\ngate\ngate.jpg\nIMAGE gate"),
    ));
    for (who, body, said) in [
        (
            "owner",
            format!("{id}\n{signature}"),
            format!("invalid: only its inspector finishes inspection {id}"),
        ),
        (
            "ines",
            format!("{id}\n"),
            "invalid: an inspection is finished with a signature".to_owned(),
        ),
        ("ines", format!("{id}\nnone"), "invalid: no file none".to_owned()),
    ] {
        let refused = send(&openworks, "/inspections/finish", who, &body);
        assert_eq!((refused.status, refused.body), (400, said));
    }
    assert_eq!(
        ok(send(
            &openworks,
            "/inspections/finish",
            "ines",
            &format!("{id}\n{signature}")
        )),
        id
    );
}

fn finished_walk(openworks: &Openworks<&TestHost>) -> (String, String) {
    let id = answered_walk(openworks);
    ok(send(
        openworks,
        "/inspections/photo-add",
        "ines",
        &format!("{id}\ngate\ngate.jpg\nIMAGE gate"),
    ));
    let signature = attach(openworks, "ines", "sign.png");
    ok(send(
        openworks,
        "/inspections/finish",
        "ines",
        &format!("{id}\n{signature}"),
    ));
    (id, signature)
}

#[test]
fn a_finished_inspection_never_changes() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let (id, signature) = finished_walk(&openworks);

    let audits = host.store().trail.audits;
    let finished = format!("invalid: inspection {id} is finished and does not change");
    for (path, body) in [
        ("/inspections/answer", format!("{id}\ndepth\n2\n")),
        ("/inspections/photo-add", format!("{id}\ngate\nmore.jpg\nIMAGE more")),
        ("/inspections/finish", format!("{id}\n{signature}")),
    ] {
        let refused = send(&openworks, path, "ines", &body);
        assert_eq!(
            (refused.status, refused.body.as_str()),
            (400, finished.as_str()),
            "{path}"
        );
    }
    let discard = send(&openworks, "/inspections/discard", "ines", &id);
    assert_eq!(
        discard.body,
        format!("invalid: inspection {id} is finished and cannot be discarded")
    );
    let store = host.store();
    assert_eq!(store.trail.audits, audits);
    assert_eq!(store.inspections[0][9], text("finished"));
    assert_eq!(store.inspections[0][12], text(&signature));
    assert_eq!(store.photos.len(), 1);
}

#[test]
fn a_started_inspection_is_discarded_by_hand_and_its_files_stay() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let id = answered_walk(&openworks);
    ok(send(
        &openworks,
        "/inspections/photo-add",
        "ines",
        &format!("{id}\ngate\ngate.jpg\nIMAGE gate"),
    ));

    assert_eq!(ok(send(&openworks, "/inspections/discard", "ines", &id)), id);

    let store = host.store();
    assert!(store.inspections.is_empty() && store.items.is_empty() && store.photos.is_empty());
    assert_eq!(store.files.len(), 1);
}

#[test]
fn a_started_inspection_shows_on_its_inspectors_today_only_until_it_is_finished() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let id = answered_walk(&openworks);
    let today = |who: &str| ok(send(&openworks, "/today/get", who, "2026-01-05\n2026-01-05"));

    assert_eq!(today("ines"), format!("inspection\t{id}\tWeekly walk"));
    assert_eq!(today("sam"), "");

    ok(send(
        &openworks,
        "/inspections/photo-add",
        "ines",
        &format!("{id}\ngate\ngate.jpg\nIMAGE gate"),
    ));
    let signature = attach(&openworks, "ines", "sign.png");
    ok(send(
        &openworks,
        "/inspections/finish",
        "ines",
        &format!("{id}\n{signature}"),
    ));
    assert_eq!(today("ines"), "");
}

#[test]
fn a_member_reaches_only_the_inspections_they_are_the_inspector_of() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();
    let template = ok(send(&openworks, "/inspection-templates/save", "owner", WALK));
    let theirs = ok(send(
        &openworks,
        "/inspections/start",
        "member",
        &format!("site\ns1\n{template}"),
    ));
    let other = ok(send(
        &openworks,
        "/inspections/start",
        "ines",
        &format!("site\ns1\n{template}"),
    ));

    let listed = ok(send(&openworks, "/inspections/list", "member", "site\ns1"));
    assert!(listed.contains(&theirs) && !listed.contains(&other), "{listed}");
    assert_eq!(send(&openworks, "/inspections/get", "member", &other).status, 404);
    assert_eq!(
        send(
            &openworks,
            "/inspections/answer",
            "member",
            &format!("{other}\ndepth\n2\n")
        )
        .status,
        404
    );
    assert_eq!(send(&openworks, "/inspections/get", "other", &theirs).status, 404);
}

fn finished_loop(host: &TestHost, openworks: &Openworks<&TestHost>) -> String {
    let id = ok(send(openworks, "/inspections/start", "ines", "job\nj1\ntest.loop"));
    let answered = ok(send(
        openworks,
        "/inspections/answer",
        "ines",
        &format!("{id}\nlevel\n7\nRead twice"),
    ));
    assert_eq!(answered, "high level");
    ok(send(
        openworks,
        "/inspections/photo-add",
        "ines",
        &format!("{id}\nlevel\ngauge.jpg\nIMAGE gauge"),
    ));
    let signature = attach(openworks, "ines", "sign.png");
    host.set_clock(60_000);
    ok(send(
        openworks,
        "/inspections/finish",
        "ines",
        &format!("{id}\n{signature}"),
    ));
    id
}

fn stored(host: &TestHost, file: &str) -> Vec<u8> {
    host.files.0.lock().unwrap()[&format!("o1/{file}")].clone()
}

fn holds(pdf: &[u8], text: &str) -> bool {
    pdf.windows(text.len()).any(|window| window == text.as_bytes())
}

#[test]
fn the_report_prints_as_text_from_the_core_template() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();
    let id = finished_loop(&host, &openworks);

    assert_eq!(
        ok(send(&openworks, "/inspections/print", "viewer", &id)),
        "Inspection INS-2023-1\nLoop, version 3\nNorth yard 1 Quay Road J-1\nInspector: ines@o.test\nfinished, started 2023-11-14 22:13 UTC\nFlagged: 1\n\n1. Level: 7\n   Note: Read twice\n   Flagged: high level\n   Photo: gauge.jpg\n\nSigned 2023-11-14 22:14 UTC: sign.png\n"
    );
}

#[test]
fn the_report_and_its_pdf_print_each_photo_s_marks_by_author_with_a_key_of_its_authors() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();
    let id = finished_loop(&host, &openworks);
    let photo = host.store().photos[0][1].clone();
    let mark = |kind: &str, note: &str, person: &str| {
        let mut row = vec![text("o1"), photo.clone(), text("m"), text(kind)];
        row.extend([Value::Int(0), Value::Int(0), Value::Null, Value::Null]);
        row.extend([text(note), text(person), text(person), Value::Int(1)]);
        row
    };
    host.store().marks = vec![mark("ellipse", "", "Ines"), mark("text", "Dial cracked", "Bo")];

    let printed = ok(send(&openworks, "/inspections/print", "viewer", &id));
    assert!(
        printed.contains(
            "   Photo: gauge.jpg\n      Circle by Ines\n      Note by Bo: Dial cracked\n      Marked by: Ines, Bo\n"
        ),
        "{printed}"
    );
    let file = ok(send(&openworks, "/inspections/report", "viewer", &id));
    let pdf = stored(&host, &file);
    assert!(pdf.starts_with(b"%PDF-") && holds(&pdf, "INS-2023-1"));
    assert_ne!(pdf, include_bytes!("goldens/inspection_report.pdf"));
}

#[test]
fn a_finished_inspection_s_report_is_a_pdf_under_the_letterhead_stored_as_a_file_and_the_same_each_time() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();
    let started = ok(send(&openworks, "/inspections/start", "ines", "site\ns1\ntest.loop"));
    let early = send(&openworks, "/inspections/report", "viewer", &started);
    assert_eq!(
        (early.status, early.body),
        (
            400,
            format!("invalid: inspection {started} is not finished and has no report yet")
        )
    );
    let id = finished_loop(&host, &openworks);
    let audits = host.store().trail.audits;

    let file = ok(send(&openworks, "/inspections/report", "viewer", &id));
    let again = ok(send(&openworks, "/inspections/report", "viewer", &id));

    let pdf = stored(&host, &file);
    assert_eq!(pdf, include_bytes!("goldens/inspection_report.pdf"));
    assert!(holds(&pdf, "Inspection INS-2023-2") && holds(&pdf, "First org"));
    assert_eq!(stored(&host, &again), pdf);
    let store = host.store();
    let row = store.files.iter().find(|f| f[1] == text(&file)).unwrap();
    assert_eq!(row[2..4], [text(&format!("inspections/{id}")), text("INS-2023-2.pdf")]);
    assert_eq!(store.trail.audits - audits, 2);
    assert_eq!(store.trail.events.last().unwrap().0, text("inspections.report"));
}

#[test]
fn a_pack_print_naming_every_field_of_the_declared_shape_renders_the_report() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();
    let id = finished_loop(&host, &openworks);

    let file = ok(send(
        &openworks,
        "/inspections/report",
        "viewer",
        &format!("{id}\ntest.every"),
    ));
    let pdf = stored(&host, &file);
    assert!(pdf.starts_with(b"%PDF-") && holds(&pdf, "INS-2023-1"));
    assert_ne!(pdf, include_bytes!("goldens/inspection_report.pdf"));
    let unknown = send(&openworks, "/inspections/report", "viewer", &format!("{id}\ntest.none"));
    assert_eq!(
        (unknown.status, unknown.body.as_str()),
        (400, "invalid: no print test.none for inspections")
    );
}

#[test]
fn a_pack_check_flags_or_refuses_an_answer_with_its_message() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();
    let id = ok(send(&openworks, "/inspections/start", "ines", "site\ns1\ntest.loop"));
    let answer = |value: &str| {
        send(
            &openworks,
            "/inspections/answer",
            "ines",
            &format!("{id}\nlevel\n{value}\n"),
        )
    };

    let refused = answer("12");
    assert_eq!(
        (refused.status, refused.body.as_str()),
        (400, "invalid: a level is 10 at most")
    );
    assert_eq!(host.store().items[0][7], text(""));
    assert_eq!(ok(answer("7")), "high level");
    assert_eq!(host.store().items[0][9], text("high level"));
    assert_eq!(ok(answer("3")), "");
    assert_eq!(host.store().items[0][9], text(""));
}

fn shaped(shape: &[(&str, Shape)], depth: usize) -> String {
    let pad = "  ".repeat(depth + 1);
    let fields: Vec<String> = shape
        .iter()
        .map(|(name, shape)| {
            let value = match shape {
                Shape::Text => r#"{"type": "string"}"#.to_owned(),
                Shape::Image => r#"{"type": "string", "format": "image"}"#.to_owned(),
                Shape::List(inner) => format!(
                    r#"{{"type": "array", "items": {{"type": "object", "properties": {}}}}}"#,
                    shaped(inner, depth + 1)
                ),
            };
            format!("{pad}\"{name}\": {value}")
        })
        .collect();
    format!("{{\n{}\n{}}}", fields.join(",\n"), "  ".repeat(depth))
}

#[test]
fn the_contract_holds_the_report_s_declared_data_shape_as_json() {
    assert_eq!(
        include_str!("../../../contract/prints/inspection_report.json").trim_end(),
        shaped(INSPECTION_REPORT, 0)
    );
}

#[test]
fn a_pack_print_naming_a_field_outside_the_shape_is_refused_and_nothing_is_stored() {
    let host = TestHost::default();
    let mut broken = pack();
    broken.prints[0].template = "#data.number #data.colour";
    let openworks = Openworks::new(&host).pack(broken).build().unwrap();
    let id = finished_loop(&host, &openworks);
    let files = host.store().files.len();

    let refused = send(
        &openworks,
        "/inspections/report",
        "viewer",
        &format!("{id}\ntest.every"),
    );
    assert_eq!(refused.status, 400);
    assert!(
        refused.body.starts_with("invalid: the print did not render"),
        "{}",
        refused.body
    );
    assert!(refused.body.contains("colour"), "{}", refused.body);
    assert_eq!(host.store().files.len(), files);
}
