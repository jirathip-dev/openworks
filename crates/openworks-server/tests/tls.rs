#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;

use openworks_server::Store;

const SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 0x04, 0xd2, 0x16, 0x2f];
const TLS_HANDSHAKE: u8 = 0x16;

fn first_bytes_sent(query: &str) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let database = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut seen = vec![0; 8];
        if socket.read_exact(&mut seen).is_err() {
            return vec![];
        }
        if seen == SSL_REQUEST {
            socket.write_all(b"S").unwrap();
            let mut record = [0; 1];
            if socket.read_exact(&mut record).is_ok() {
                seen.push(record[0]);
            }
        }
        seen
    });
    let url = format!("postgres://demo@127.0.0.1:{port}/demo{query}");
    assert!(Store::connect(&url, PathBuf::from("files")).is_err());
    database.join().unwrap()
}

#[test]
fn a_url_that_requires_ssl_starts_a_tls_handshake() {
    let sent = first_bytes_sent("?sslmode=require");

    assert_eq!(sent, [SSL_REQUEST.as_slice(), &[TLS_HANDSHAKE]].concat());
}

#[test]
fn a_url_without_sslmode_connects_in_plain_text() {
    let sent = first_bytes_sent("");

    assert_ne!(sent.get(..8), Some(SSL_REQUEST.as_slice()));
    assert_eq!(sent.get(4..8), Some([0, 3, 0, 0].as_slice()));
}
