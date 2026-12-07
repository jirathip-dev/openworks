#![allow(clippy::unwrap_used, clippy::panic, reason = "a failing test panics")]

use openworks_core::{Fail, Letterhead, pdf};

const SHEET: &str = include_str!("print/sheet.typ");
const DATA: &str = include_str!("print/sheet.json");

fn letterhead() -> Letterhead {
    Letterhead {
        image: Some(include_bytes!("print/logo.png").to_vec()),
        name: "Siam Works Co., Ltd.".to_owned(),
        address: vec!["99 Rama IV Road".to_owned(), "กรุงเทพมหานคร 10110".to_owned()],
    }
}

fn holds(pdf: &[u8], text: &str) -> bool {
    pdf.windows(text.len()).any(|window| window == text.as_bytes())
}

#[test]
fn a_template_prints_its_data_under_the_letterhead_as_the_same_bytes_each_time() {
    let printed = pdf(SHEET, DATA, &[], &letterhead()).unwrap();

    assert!(printed.starts_with(b"%PDF-"));
    assert_eq!(printed, pdf(SHEET, DATA, &[], &letterhead()).unwrap());
    assert_eq!(printed, include_bytes!("print/sheet.pdf"));
    assert!(holds(&printed, "Sheet S-1"));
    assert!(holds(&printed, "Siam Works Co., Ltd."));
}

#[test]
fn another_letterhead_heads_the_same_sheet() {
    let named = Letterhead {
        image: None,
        name: "First org".to_owned(),
        address: Vec::new(),
    };
    let printed = pdf(SHEET, DATA, &[], &named).unwrap();

    assert!(holds(&printed, "First org"));
    assert!(!holds(&printed, "Siam Works"));
    assert_ne!(printed, pdf(SHEET, DATA, &[], &letterhead()).unwrap());
}

#[test]
fn a_template_or_letterhead_that_does_not_render_is_refused() {
    let Err(Fail::Invalid(why)) = pdf("#data.missing", DATA, &[], &letterhead()) else {
        panic!("a missing field renders");
    };
    assert!(why.starts_with("the print did not render: "), "{why}");

    let broken = Letterhead {
        image: Some(b"not an image".to_vec()),
        ..letterhead()
    };
    assert!(matches!(pdf(SHEET, DATA, &[], &broken), Err(Fail::Invalid(_))));
    assert!(matches!(
        pdf(SHEET, "not json", &[], &letterhead()),
        Err(Fail::Invalid(_))
    ));
}

#[test]
fn a_template_that_loads_a_bibliography_or_csl_file_is_refused() {
    for template in [
        r#"#bibliography("refs.bib")"#,
        r#"#bibliography("refs.yml", style: "style.csl")"#,
        r#"#cite(<key>, style: "style.csl")"#,
    ] {
        let Err(Fail::Invalid(why)) = pdf(template, DATA, &[], &letterhead()) else {
            panic!("{template} renders");
        };
        assert!(why.contains("access denied"), "{template}: {why}");
    }
}

#[test]
fn a_placed_file_that_is_not_an_image_or_a_readable_pdf_is_refused_by_name() {
    for (name, content) in [
        ("notes.txt", b"plain words".to_vec()),
        ("broken.pdf", b"%PDF-1.7 cut short".to_vec()),
    ] {
        let Err(Fail::Invalid(why)) = pdf(SHEET, DATA, &[(name.to_owned(), content)], &letterhead()) else {
            panic!("{name} renders");
        };
        assert_eq!(why, format!("{name} is not an image or a PDF that can be read"));
    }
}
