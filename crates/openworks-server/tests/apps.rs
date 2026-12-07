#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::env;
use std::path::PathBuf;

use openworks::Openworks;
use openworks_server::http::{Answer, Asked};
use openworks_server::{Mode, Own, Server, Store, web};
use serde_json::{Value as Json, json};

const HOST: &str = "works.test";

const INDEX: &str =
    "<!doctype html><html><head><script src=\"/assets/app.js\"></script></head><body><main></main></body></html>";

fn bundle() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("apps-bundle");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("index.html"), INDEX).unwrap();
    root
}

fn asked(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Asked {
    Asked {
        method: method.to_owned(),
        path: path.to_owned(),
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        body: body.as_bytes().to_vec(),
    }
}

fn get(server: &Server, path: &str) -> Answer {
    server.answer(&asked("GET", path, &[("Host", HOST)], ""))
}

fn from(server: &Server, page: &str, cookie: &str, path: &str) -> Answer {
    let origin = format!("https://{HOST}");
    let referer = format!("{origin}{page}");
    let headers = [
        ("Host", HOST),
        ("Origin", origin.as_str()),
        ("Referer", referer.as_str()),
        ("Cookie", cookie),
    ];
    server.answer(&asked("POST", path, &headers, ""))
}

fn said(answer: &Answer) -> String {
    String::from_utf8(answer.body.clone()).unwrap()
}

fn set_cookie(answer: &Answer) -> String {
    let found = answer.headers.iter().find(|(name, _)| *name == "Set-Cookie");
    found.map_or_else(String::new, |(_, value)| value.clone())
}

fn cookie_of(answer: &Answer) -> String {
    format!("theme=dark; {}", set_cookie(answer).split(';').next().unwrap())
}

fn sign_in(server: &Server, org: &str) -> Answer {
    let body = json!({"org": org, "email": "lead@o.test"}).to_string();
    let signed = server.answer(&asked("POST", "/auth/demo", &[("Host", HOST)], &body));
    assert_eq!(signed.status, 200, "{}", said(&signed));
    signed
}

fn each_core_app_is_its_own_install(server: &Server) {
    for (path, name, short) in [
        ("/site", "openworks Site", "Site"),
        ("/reports", "openworks Reports", "Reports"),
        ("/delivery", "openworks Delivery", "Delivery"),
    ] {
        let at = format!("{path}/");
        let manifest = get(server, &format!("{path}/manifest.webmanifest"));
        assert_eq!((manifest.status, manifest.kind), (200, "application/manifest+json"));
        let manifest: Json = serde_json::from_slice(&manifest.body).unwrap();
        assert_eq!(
            [&manifest["id"], &manifest["start_url"], &manifest["scope"]],
            [&json!(at), &json!(at), &json!(at)]
        );
        assert_eq!(
            [&manifest["name"], &manifest["short_name"], &manifest["display"]],
            [&json!(name), &json!(short), &json!("standalone")]
        );
        let icons: Vec<(String, String, String)> = manifest["icons"]
            .as_array()
            .unwrap()
            .iter()
            .map(|icon| {
                let field = |key: &str| icon[key].as_str().unwrap().to_owned();
                (field("src"), field("sizes"), field("purpose"))
            })
            .collect();
        for (src, sizes, purpose) in &icons {
            assert!(src.starts_with(&at), "{src}");
            let icon = get(server, src);
            assert_eq!((icon.status, icon.kind), (200, "image/png"), "{src}");
            assert!(!sizes.is_empty() && !purpose.is_empty());
        }
        let sizes: Vec<(&str, &str)> = icons.iter().map(|(_, s, p)| (s.as_str(), p.as_str())).collect();
        assert_eq!(sizes, [("192x192", "any"), ("512x512", "any"), ("512x512", "maskable")]);

        let moved = get(server, path);
        assert_eq!(moved.status, 308);
        assert_eq!(moved.headers, [("Location", at.clone())]);

        let page = said(&get(server, &format!("{path}/no/such/file.js")));
        assert!(
            page.starts_with(&format!(
                "<!doctype html><html><head><link rel=\"manifest\" href=\"{path}/manifest.webmanifest\">"
            )),
            "{page}"
        );
        assert!(
            page.ends_with(
                &INDEX[INDEX.find("<script").unwrap()..].replace("<body>", &format!("<body>{}", web::BANNER))
            )
        );
    }
    let main = said(&get(server, "/projects/p1"));
    assert_eq!(main, INDEX.replace("<body>", &format!("<body>{}", web::BANNER)));
    assert!(!said(&get(server, "/reports/today")).contains("/site/manifest.webmanifest"));
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn phone_apps_install_by_themselves_and_share_one_sign_in() {
    let url = env::var("OPENWORKS_TEST_DATABASE_URL")
        .expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to");
    let store = Store::connect(&url, PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("apps-files")).unwrap();
    store.migrate().unwrap();
    let server = Server::new(&store, Mode::Demo { sandboxes: 5 }, bundle()).unwrap();
    let org = server.init("Works", "lead@o.test").unwrap().0;

    each_core_app_is_its_own_install(&server);
    let paths: Vec<&str> = Openworks::new(&store)
        .build()
        .unwrap()
        .apps()
        .iter()
        .map(|app| app.path)
        .collect();
    for own in Own::ALL {
        let (_, route) = own.route();
        assert!(!paths.iter().any(|app| route.starts_with(app)), "{route}");
    }

    let signed = sign_in(&server, &org);
    let cookie = cookie_of(&signed);
    let other_device = cookie_of(&sign_in(&server, &org));
    assert_eq!(
        set_cookie(&signed),
        format!(
            "openworks={}; Path=/; Max-Age=2592000; HttpOnly; Secure; SameSite=Strict",
            serde_json::from_slice::<Json>(&signed.body).unwrap()["token"]
                .as_str()
                .unwrap()
        )
    );
    assert_eq!(from(&server, "/site/", &cookie, "/orgs/list").status, 200);
    assert_eq!(from(&server, "/reports/", &cookie, "/orgs/list").status, 200);
    assert_eq!(from(&server, "/delivery/", &other_device, "/orgs/list").status, 200);
    let forged = [
        ("Host", HOST),
        ("Origin", "https://elsewhere.test"),
        ("Cookie", cookie.as_str()),
    ];
    assert_eq!(server.answer(&asked("POST", "/orgs/list", &forged, "")).status, 401);
    let assistant = from(&server, "/site/", &cookie, "/auth/tokens");
    let assistant = serde_json::from_slice::<Json>(&assistant.body).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let bearer = format!("Bearer {assistant}");

    let out = from(&server, "/reports/", &cookie, "/auth/sign-out");

    assert_eq!(out.status, 200, "{}", said(&out));
    assert_eq!(
        set_cookie(&out),
        "openworks=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Strict"
    );
    assert_eq!(from(&server, "/site/", &cookie, "/orgs/list").status, 401);
    assert_eq!(from(&server, "/delivery/", &other_device, "/orgs/list").status, 401);
    let by_assistant = asked("POST", "/orgs/list", &[("Authorization", bearer.as_str())], "");
    assert_eq!(server.answer(&by_assistant).status, 200);
}
