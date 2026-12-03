#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

#[allow(dead_code, reason = "only the issuer is started here")]
mod issuer_double;

use std::env;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};

use issuer_double::{CLIENT, start};
use openworks::Host;
use openworks_core::Value;
use openworks_server::{Store, web};

const UNMARK: &str = "delete from server.demo_seed";
const MARK: &str = "insert into server.demo_seed (seeded_at) values (0)";
const DEMO_ORG: &str = "insert into works.orgs (org_id, name, created_at) values ($1, 'Demo works', 0)";

fn server(words: &[&str], database: Option<&str>, issuer: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_openworks-server"));
    command
        .args(words)
        .env_remove("OPENWORKS_DATABASE_URL")
        .env("OPENWORKS_ISSUER", issuer)
        .env("OPENWORKS_CLIENT_ID", CLIENT)
        .env("OPENWORKS_WEB", "no-bundle")
        .env(
            "OPENWORKS_FILES",
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("main-files"),
        );
    if let Some(url) = database {
        command.env("OPENWORKS_DATABASE_URL", url);
    }
    command
}

fn run(words: &[&str], database: Option<&str>, issuer: &str) -> Output {
    server(words, database, issuer).output().unwrap()
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

fn address_of(serving: &mut Child) -> String {
    let mut line = String::new();
    BufReader::new(serving.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    line.trim()
        .strip_prefix("serving on ")
        .unwrap_or_else(|| panic!("serve said {line:?} instead of its address"))
        .to_owned()
}

fn config_from(serving: &mut Child) -> String {
    let address = address_of(serving);
    let mut stream = TcpStream::connect(&address).unwrap();
    write!(stream, "GET /auth/config HTTP/1.1\r\nHost: {address}\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn the_server_asks_for_its_database_before_anything_else() {
    let output = run(&["serve"], None, "http://127.0.0.1:9");

    assert!(!output.status.success());
    assert_eq!(said(&output).trim(), "set OPENWORKS_DATABASE_URL");
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_server_migrates_inits_serves_and_names_its_words_otherwise() {
    let url = env::var("OPENWORKS_TEST_DATABASE_URL")
        .expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to");
    let issuer = start();

    let migrated = run(&["migrate"], Some(&url), &issuer);
    assert!(migrated.status.success(), "{}", said(&migrated));
    assert_eq!(said(&migrated).trim(), "migrated");

    let first = run(&["init", "Main works", "owner@main.test"], Some(&url), &issuer);
    let again = run(&["init", "Again", "someone@main.test"], Some(&url), &issuer);
    assert!(first.status.success(), "{}", said(&first));
    assert_ne!(said(&first).trim(), "");
    assert_eq!(said(&again), said(&first));

    let unknown = run(&["start"], Some(&url), &issuer);
    assert!(!unknown.status.success());
    assert!(said(&unknown).starts_with("usage: openworks-server migrate"));

    let mut serving = server(&["serve"], Some(&url), &issuer)
        .env("OPENWORKS_ADDRESS", "127.0.0.1:0")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let answer = config_from(&mut serving);
    serving.kill().unwrap();
    serving.wait().unwrap();

    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body).unwrap(),
        serde_json::json!({"issuer": issuer, "client_id": CLIENT})
    );
}

fn exchange(address: &str, method: &str, path: &str, token: &str, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nIdempotency-Key: {path}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    (head[9..12].parse().unwrap(), body.to_owned())
}

fn write(store: &Store, statements: &[(&'static str, &[Value])]) {
    store
        .transact(&mut |tx| {
            for (sql, values) in statements {
                tx.run(sql, values)?;
            }
            Ok(())
        })
        .unwrap();
}

fn seed_demo(store: &Store) -> String {
    let org = store.id().0;
    let owner = ["owner@demo.test", "owner"].map(|text| Value::Text(text.to_owned()));
    let [email, role] = owner;
    let id = Value::Text(org.clone());
    write(
        store,
        &[
            (MARK, &[]),
            (DEMO_ORG, std::slice::from_ref(&id)),
            (openworks_db::members::SET, &[id.clone(), email, role]),
        ],
    );
    org
}

fn serve_demo(url: &str, issuer: &str) -> (Child, String) {
    let bundle = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo-bundle");
    std::fs::create_dir_all(&bundle).unwrap();
    std::fs::write(bundle.join("index.html"), "<html><body><main></main></body></html>").unwrap();
    let mut serving = server(&["serve"], Some(url), issuer)
        .env("DEMO_MODE", "1")
        .env("OPENWORKS_WEB", &bundle)
        .env("OPENWORKS_ADDRESS", "127.0.0.1:0")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let address = address_of(&mut serving);
    (serving, address)
}

fn demo_token(address: &str, org: &str) -> String {
    let body = serde_json::json!({"org": org, "email": "owner@demo.test"}).to_string();
    let (status, said) = exchange(address, "POST", "/auth/demo", "", &body);
    assert_eq!(status, 200, "{said}");
    let token: serde_json::Value = serde_json::from_str(&said).unwrap();
    token["token"].as_str().unwrap().to_owned()
}

#[test]
#[ignore = "needs a Postgres in OPENWORKS_TEST_DATABASE_URL; the local/postgres gate runs it"]
fn the_public_demo_starts_only_on_the_demo_seed_and_strips_what_a_stranger_could_abuse() {
    let url = env::var("OPENWORKS_TEST_DATABASE_URL")
        .expect("OPENWORKS_TEST_DATABASE_URL names the Postgres this test writes to");
    let unreachable_issuer = "http://127.0.0.1:9";
    let store = Store::connect(&url, PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("demo-files")).unwrap();
    store.migrate().unwrap();
    write(&store, &[(UNMARK, &[])]);

    let unseeded = server(&["serve"], Some(&url), unreachable_issuer)
        .env("DEMO_MODE", "1")
        .output()
        .unwrap();
    assert!(!unseeded.status.success());
    assert_eq!(
        said(&unseeded).trim(),
        "DEMO_MODE is set but this database holds no demo seed; refusing to start the public demo on it"
    );

    let org = seed_demo(&store);
    let (mut serving, address) = serve_demo(&url, unreachable_issuer);
    let config = exchange(&address, "GET", "/auth/config", "", "");
    let token = demo_token(&address, &org);
    let upload = exchange(&address, "POST", "/files/attach", &token, "photos\nsite.txt\nhello");
    let pages = ["/", "/projects/p1"].map(|path| exchange(&address, "GET", path, "", ""));
    let burst: Vec<u16> = (0..120)
        .map(|_| exchange(&address, "GET", "/auth/config", "", "").0)
        .collect();
    serving.kill().unwrap();
    serving.wait().unwrap();
    write(&store, &[(UNMARK, &[])]);

    assert_eq!(config, (200, r#"{"demo":true}"#.to_owned()));
    assert_eq!(
        upload,
        (400, "invalid: storing files is off on the public demo".to_owned())
    );
    for (status, page) in pages {
        assert_eq!(status, 200);
        assert!(
            page.starts_with(&format!("<html><body>{}<main>", web::BANNER)),
            "{page}"
        );
    }
    assert_eq!(burst.iter().position(|status| *status == 429), Some(115), "{burst:?}");
}
