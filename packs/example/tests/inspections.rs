#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

#[path = "../../../crates/openworks/tests/inspecting/mod.rs"]
mod inspecting;
#[path = "../../../crates/openworks/tests/memory/mod.rs"]
mod memory;
#[path = "../../../crates/openworks/tests/table/mod.rs"]
mod table;

use memory::{ok, send};
use openworks::Openworks;
use openworks_pack_example::pack;
use table::text;

type TestHost = memory::TestHost<inspecting::Store>;

#[test]
fn the_example_check_refuses_a_percent_out_of_range_and_flags_a_low_one_on_its_checklist() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();
    let id = ok(send(
        &openworks,
        "/inspections/start",
        "ines",
        "site\ns1\nexample.handover",
    ));
    let answer = |value: &str| {
        send(
            &openworks,
            "/inspections/answer",
            "ines",
            &format!("{id}\nfilled\n{value}\n"),
        )
    };

    let refused = answer("140");
    assert_eq!(
        (refused.status, refused.body.as_str()),
        (400, "invalid: a percent is from 0 to 100")
    );
    assert_eq!(host.store().items[1][7], text(""));
    assert_eq!(ok(answer("12")), "under 20%: tell the site lead");
    assert_eq!(host.store().items[1][9], text("under 20%: tell the site lead"));
    assert_eq!(ok(answer("60")), "");
    assert_eq!(host.store().items[1][9], text(""));
}

#[test]
fn the_example_print_renders_a_finished_inspection_s_report_to_a_pdf() {
    let host = TestHost::default();
    let openworks = Openworks::new(&host).pack(pack()).build().unwrap();
    let post = |path: &str, body: &str| ok(send(&openworks, path, "ines", body));
    let id = post("/inspections/start", "site\ns1\nexample.handover");
    post("/inspections/answer", &format!("{id}\nclear\npass\n"));
    post("/inspections/answer", &format!("{id}\nfilled\n12\n"));
    post("/inspections/photo-add", &format!("{id}\nseen\narea.jpg\nIMAGE area"));
    let signature = post("/files/attach", "inspections\nsign.png\nIMAGE sign");
    post("/inspections/finish", &format!("{id}\n{signature}"));

    let file = post("/inspections/report", &format!("{id}\nexample.inspection"));

    let pdf = host.files.0.lock().unwrap()[&format!("o1/{file}")].clone();
    assert!(pdf.starts_with(b"%PDF-"));
    let title = b"Handover INS-2023-1";
    assert!(pdf.windows(title.len()).any(|window| window == title));
}
