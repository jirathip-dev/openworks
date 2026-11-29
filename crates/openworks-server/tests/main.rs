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

fn config_from(serving: &mut Child) -> String {
    let mut line = String::new();
    BufReader::new(serving.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    let address = line
        .trim()
        .strip_prefix("serving on ")
        .unwrap_or_else(|| panic!("serve said {line:?} instead of its address"));
    let mut stream = TcpStream::connect(address).unwrap();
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
