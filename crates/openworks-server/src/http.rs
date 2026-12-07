use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const HEAD_LIMIT: u64 = 64 * 1024;
const BODY_LIMIT: usize = 32 * 1024 * 1024;

/// One HTTP request: its method, path without the query, headers and body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// One HTTP response: its status, content type, other headers and body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub kind: &'static str,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Asked {
    /// The value of a header, by its name in any case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(named, _)| named.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The bearer token the request carries, else an empty one.
    pub fn bearer(&self) -> &str {
        self.header("authorization")
            .and_then(|value| value.strip_prefix("Bearer "))
            .unwrap_or_default()
            .trim()
    }
}

impl Answer {
    /// A plain-text answer.
    pub fn text(status: u16, body: &str) -> Self {
        Self {
            status,
            kind: "text/plain; charset=utf-8",
            headers: Vec::new(),
            body: body.as_bytes().to_vec(),
        }
    }

    /// A JSON answer.
    pub fn json(status: u16, body: String) -> Self {
        Self {
            status,
            kind: "application/json",
            headers: Vec::new(),
            body: body.into_bytes(),
        }
    }

    /// A file of its content type.
    pub fn file(kind: &'static str, body: Vec<u8>) -> Self {
        Self {
            status: 200,
            kind,
            headers: Vec::new(),
            body,
        }
    }

    /// A permanent move to `to`.
    pub fn moved(to: &str) -> Self {
        Self {
            headers: vec![("Location", to.to_owned())],
            ..Self::text(308, to)
        }
    }

    /// The same answer with one more header.
    #[must_use]
    pub fn with(mut self, header: (&'static str, String)) -> Self {
        self.headers.push(header);
        self
    }
}

/// Reads one request; refuses it with the answer to send when it is not one this server reads.
pub fn read(stream: impl Read) -> Result<Asked, Answer> {
    let mut reader = BufReader::new(stream);
    let mut head = (&mut reader).take(HEAD_LIMIT);
    let mut line = String::new();
    head.read_line(&mut line).map_err(|_| refused(400))?;
    let mut words = line.split_whitespace();
    let (Some(method), Some(target)) = (words.next(), words.next()) else {
        return Err(refused(400));
    };
    let mut asked = Asked {
        method: method.to_owned(),
        path: target.split('?').next().unwrap_or_default().to_owned(),
        ..Asked::default()
    };
    loop {
        line.clear();
        if head.read_line(&mut line).map_err(|_| refused(400))? == 0 {
            return Err(refused(431));
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').ok_or_else(|| refused(400))?;
        asked.headers.push((name.trim().to_owned(), value.trim().to_owned()));
    }
    if asked.header("transfer-encoding").is_some() {
        return Err(refused(411));
    }
    let length = asked.header("content-length").map_or(Ok(0), str::parse::<usize>);
    let length = length.map_err(|_| refused(400))?;
    if length > BODY_LIMIT {
        return Err(refused(413));
    }
    asked.body = vec![0; length];
    reader.read_exact(&mut asked.body).map_err(|_| refused(400))?;
    Ok(asked)
}

/// Writes an answer and closes the exchange.
pub fn write(mut stream: impl Write, answer: &Answer) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        answer.status,
        reason(answer.status),
        answer.kind,
        answer.body.len()
    )?;
    for (name, value) in &answer.headers {
        write!(stream, "{name}: {value}\r\n")?;
    }
    stream.write_all(b"\r\n")?;
    stream.write_all(&answer.body)?;
    stream.flush()
}

fn refused(status: u16) -> Answer {
    Answer::text(status, reason(status))
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Content Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    }
}

/// The time `serve` reads and the wait for the next connection it sleeps in.
pub trait Clock {
    fn now(&self) -> Duration;
    fn wait(&self, streams: &Receiver<TcpStream>, timeout: Duration) -> Result<TcpStream, RecvTimeoutError>;
}

/// The wall clock, counting from when it started.
pub struct Wall(Instant);

impl Wall {
    /// A wall clock that starts now.
    #[must_use]
    pub fn start() -> Self {
        Self(Instant::now())
    }
}

impl Clock for Wall {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn wait(&self, streams: &Receiver<TcpStream>, timeout: Duration) -> Result<TcpStream, RecvTimeoutError> {
        streams.recv_timeout(timeout)
    }
}

/// Hands each connection on `listener` to `reply` one at a time, running `due` at once and then every `every` by `clock`.
pub fn serve(listener: TcpListener, every: Duration, clock: &impl Clock, reply: impl Fn(&TcpStream), due: impl Fn()) {
    let (send, streams) = mpsc::channel::<TcpStream>();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if send.send(stream).is_err() {
                break;
            }
        }
    });
    let mut next = clock.now();
    loop {
        match clock.wait(&streams, next.saturating_sub(clock.now())) {
            Ok(stream) => reply(&stream),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if clock.now() >= next {
            due();
            next = clock.now() + every;
        }
    }
}
