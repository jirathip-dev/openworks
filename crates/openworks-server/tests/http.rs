#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failing test panics"
)]

use std::io::Read as _;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use openworks_server::http::{self, Answer};

fn served(every: Duration, due: impl Fn() + Send + 'static) -> (SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    thread::spawn(move || {
        http::serve(
            listener,
            every,
            |stream| http::write(stream, &Answer::text(200, &counted.load(Ordering::SeqCst).to_string())).unwrap(),
            || {
                counted.fetch_add(1, Ordering::SeqCst);
                due();
            },
        );
    });
    (address, runs)
}

fn get(address: SocketAddr) -> String {
    let mut said = String::new();
    TcpStream::connect(address).unwrap().read_to_string(&mut said).unwrap();
    said
}

#[test]
fn a_request_is_read_with_its_path_headers_and_body() {
    let raw = b"POST /clients/save?x=1 HTTP/1.1\r\nAuthorization: Bearer abc\r\nIdempotency-Key: k1\r\nContent-Length: 5\r\n\r\nhello";

    let asked = http::read(&raw[..]).unwrap();

    assert_eq!(asked.method, "POST");
    assert_eq!(asked.path, "/clients/save");
    assert_eq!(asked.bearer(), "abc");
    assert_eq!(asked.header("idempotency-key"), Some("k1"));
    assert_eq!(asked.body, b"hello");
}

#[test]
fn a_chunked_body_a_short_body_or_a_huge_body_is_refused() {
    let chunked = b"POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
    let short = b"POST / HTTP/1.1\r\nContent-Length: 9\r\n\r\nhello";
    let huge = b"POST / HTTP/1.1\r\nContent-Length: 999999999999\r\n\r\n";

    assert_eq!(http::read(&chunked[..]).unwrap_err().status, 411);
    assert_eq!(http::read(&short[..]).unwrap_err().status, 400);
    assert_eq!(http::read(&huge[..]).unwrap_err().status, 413);
}

#[test]
fn an_answer_is_written_with_its_status_type_and_length() {
    let mut written = Vec::new();

    http::write(&mut written, &Answer::json(202, r#"{"proposal":"p1"}"#.to_owned())).unwrap();

    assert_eq!(
        String::from_utf8(written).unwrap(),
        "HTTP/1.1 202 Accepted\r\nContent-Type: application/json\r\nContent-Length: 17\r\nConnection: close\r\n\r\n{\"proposal\":\"p1\"}"
    );
}

#[test]
fn due_work_runs_once_at_start_and_not_again_per_request_before_it_is_due() {
    let (address, runs) = served(Duration::from_secs(3600), || {});

    let answers: Vec<String> = (0..3).map(|_| get(address)).collect();

    assert!(answers[2].ends_with("\r\n\r\n1"), "{}", answers[2]);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[test]
fn due_work_runs_again_every_interval_while_no_request_comes() {
    let (tell, told) = mpsc::channel();
    served(Duration::from_millis(1), move || tell.send(()).unwrap_or_default());

    for _ in 0..3 {
        told.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}
