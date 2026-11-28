#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::env;
use std::process::{Command, Output};

fn run(words: &[&str], database: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_openworks-server"));
    command.args(words).env_remove("OPENWORKS_DATABASE_URL");
    if let Some(url) = database {
        command.env("OPENWORKS_DATABASE_URL", url);
    }
    command.output().unwrap()
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

#[test]
fn the_server_asks_for_its_database_before_anything_else() {
    let output = run(&["serve"], None);

    assert!(!output.status.success());
    assert_eq!(said(&output).trim(), "set OPENWORKS_DATABASE_URL");
}

#[test]
fn the_server_migrates_and_names_its_words_otherwise() {
    let Ok(url) = env::var("OPENWORKS_TEST_DATABASE_URL") else {
        return;
    };

    let migrated = run(&["migrate"], Some(&url));
    let unknown = run(&["start"], Some(&url));

    assert!(migrated.status.success(), "{}", said(&migrated));
    assert_eq!(said(&migrated).trim(), "migrated");
    assert!(!unknown.status.success());
    assert!(said(&unknown).starts_with("usage: openworks-server migrate"));
}
