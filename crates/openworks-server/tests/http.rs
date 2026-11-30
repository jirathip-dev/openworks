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
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use openworks_server::http::{self, Answer, Clock};

const LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone)]
struct Fake {
    passed: Arc<Mutex<Duration>>,
    quiet_waits: Arc<Mutex<usize>>,
}

impl Fake {
    fn new(quiet_waits: usize) -> Self {
        Self {
            passed: Arc::default(),
            quiet_waits: Arc::new(Mutex::new(quiet_waits)),
        }
    }
}

impl Clock for Fake {
    fn now(&self) -> Duration {
        *self.passed.lock().unwrap()
    }

    fn wait(&self, streams: &Receiver<TcpStream>, timeout: Duration) -> Result<TcpStream, RecvTimeoutError> {
        let mut left = self.quiet_waits.lock().unwrap();
        if *left > 0 {
            *left -= 1;
            *self.passed.lock().unwrap() += timeout;
            return Err(RecvTimeoutError::Timeout);
        }
        drop(left);
        streams.recv_timeout(LIMIT)
    }
}

fn served(every: Duration, clock: Fake, due: impl Fn() + Send + 'static) -> (SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    thread::spawn(move || {
        http::serve(
            listener,
            every,
            &clock,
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
    let mut stream = TcpStream::connect(address).unwrap();
    stream.set_read_timeout(Some(LIMIT)).unwrap();
    stream.read_to_string(&mut said).unwrap();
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
    let (address, runs) = served(Duration::from_secs(3600), Fake::new(0), || {});

    let answers: Vec<String> = (0..3).map(|_| get(address)).collect();

    assert!(answers[2].ends_with("\r\n\r\n1"), "{}", answers[2]);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[test]
fn due_work_runs_again_every_interval_while_no_request_comes() {
    let every = Duration::from_secs(3600);
    let clock = Fake::new(3);
    let (tell, told) = mpsc::channel();
    let read = clock.clone();
    served(every, clock, move || tell.send(read.now()).unwrap_or_default());

    let ran: Vec<Duration> = (0..3).map(|_| told.recv_timeout(LIMIT).unwrap()).collect();

    assert_eq!(ran, [Duration::ZERO, every, every * 2]);
}
