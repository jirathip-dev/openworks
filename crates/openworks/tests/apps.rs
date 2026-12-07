#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

#[expect(dead_code, reason = "an app's files read no row")]
mod common;

use common::TestHost;
use openworks::{Openworks, Refused, Served};
use openworks_core::{App, Icons, Mount, Pack};

const YARD: App = App {
    path: "/yard",
    name: "Host <Yard>",
    short_name: "Yard \"&\"",
    icons: Icons {
        small: b"small",
        large: b"large",
        maskable: b"maskable",
    },
    entry: "crew",
};

fn manifest(path: &str, name: &str, short_name: &str) -> String {
    format!(
        concat!(
            r#"{{"id":"{p}/","name":"{n}","short_name":"{s}","start_url":"{p}/","scope":"{p}/","display":"standalone","icons":["#,
            r#"{{"src":"{p}/icon-192.png","sizes":"192x192","type":"image/png","purpose":"any"}},"#,
            r#"{{"src":"{p}/icon-512.png","sizes":"512x512","type":"image/png","purpose":"any"}},"#,
            r#"{{"src":"{p}/icon-maskable.png","sizes":"512x512","type":"image/png","purpose":"maskable"}}]}}"#
        ),
        p = path,
        n = name,
        s = short_name
    )
}

fn file(served: Option<Served>) -> (&'static str, Vec<u8>) {
    match served {
        Some(Served::File { kind, body }) => (kind, body),
        other => panic!("not a file: {other:?}"),
    }
}

#[test]
fn the_core_ships_site_reports_and_delivery_each_with_its_own_manifest_scope_and_icons() {
    let host: TestHost = TestHost::default();
    let openworks = Openworks::new(&host).build().unwrap();

    let paths: Vec<&str> = openworks.apps().iter().map(|app| app.path).collect();
    assert_eq!(paths, ["/delivery", "/reports", "/site"]);
    for (path, name, short, entry) in [
        ("/site", "openworks Site", "Site", "today"),
        ("/reports", "openworks Reports", "Reports", "reports"),
        ("/delivery", "openworks Delivery", "Delivery", "today"),
    ] {
        let (kind, body) = file(openworks.app(&format!("{path}/manifest.webmanifest")));
        assert_eq!(kind, "application/manifest+json");
        assert_eq!(String::from_utf8(body).unwrap(), manifest(path, name, short));
        for (icon, size) in [("icon-192.png", 192), ("icon-512.png", 512), ("icon-maskable.png", 512)] {
            let (kind, body) = file(openworks.app(&format!("{path}/{icon}")));
            assert_eq!(kind, "image/png");
            assert_eq!(&body[..8], b"\x89PNG\r\n\x1a\n", "{path}/{icon}");
            assert_eq!(
                u32::from_be_bytes(body[16..20].try_into().unwrap()),
                size,
                "{path}/{icon}"
            );
        }
        assert_eq!(
            openworks.app(&format!("{path}/no/such.js")),
            Some(Served::Page {
                head: format!(
                    r#"<link rel="manifest" href="{path}/manifest.webmanifest"><link rel="apple-touch-icon" href="{path}/icon-192.png"><meta name="apple-mobile-web-app-title" content="{short}"><meta name="openworks-entry" content="{entry}">"#
                )
            })
        );
        assert_eq!(openworks.app(path), Some(Served::Moved(format!("{path}/"))));
    }
    let site = file(openworks.app("/site/icon-192.png")).1;
    assert_ne!(site, file(openworks.app("/reports/icon-192.png")).1);
    assert_eq!(openworks.app("/sites"), None);
    assert_eq!(openworks.app("/sites/list"), None);
    assert_eq!(openworks.app("/"), None);
}

#[test]
fn a_host_app_is_served_with_its_manifest_icons_and_escaped_page_head() {
    let host: TestHost = TestHost::default();
    let openworks = Openworks::new(&host).app(YARD).build().unwrap();

    assert_eq!(openworks.apps().last(), Some(&YARD));
    let (_, body) = file(openworks.app("/yard/manifest.webmanifest"));
    assert_eq!(
        String::from_utf8(body).unwrap(),
        manifest("/yard", "Host <Yard>", r#"Yard \"&\""#)
    );
    assert_eq!(file(openworks.app("/yard/icon-maskable.png")).1, b"maskable");
    let Some(Served::Page { head }) = openworks.app("/yard/crew/today") else {
        panic!("not a page");
    };
    assert!(head.contains(r#"content="Yard &quot;&amp;&quot;""#), "{head}");
    assert!(
        head.contains(r#"<meta name="openworks-entry" content="crew">"#),
        "{head}"
    );
}

#[test]
fn a_pack_brings_its_app_as_it_brings_its_routes() {
    let host: TestHost = TestHost::default();
    let pack = Pack {
        apps: vec![YARD],
        ..Pack::default()
    };

    let openworks = Openworks::new(&host).pack(pack).build().unwrap();

    assert!(matches!(openworks.app("/yard/"), Some(Served::Page { .. })));
}

#[test]
fn an_app_at_a_path_in_use_is_refused_at_start_naming_both() {
    let refused = |app: App, mount: Option<Mount>| {
        let host: TestHost = TestHost::default();
        let builder = Openworks::new(&host).app(app);
        let builder = match mount {
            Some(mount) => builder.mount(mount),
            None => builder,
        };
        builder.build().err()
    };
    let clash = |path: &str, with: &str| {
        Some(Refused::AppClash {
            path: path.to_owned(),
            app: "Host <Yard>".to_owned(),
            with: with.to_owned(),
        })
    };

    assert_eq!(
        refused(App { path: "/today", ..YARD }, None),
        clash("/today", "the routes under /today")
    );
    assert_eq!(
        refused(App { path: "/site", ..YARD }, None),
        clash("/site", "the app openworks Site")
    );
    assert_eq!(
        refused(YARD, Some(Mount::new("/yard/stock", "stock"))),
        clash("/yard", "the routes under /yard/stock")
    );
    for path in ["/", "yard", "/Yard", "/yard/stock", "/yard_2", ""] {
        assert_eq!(
            refused(App { path, ..YARD }, None),
            Some(Refused::AppPath {
                path: path.to_owned(),
                app: "Host <Yard>".to_owned(),
            }),
            "{path}"
        );
    }
}
