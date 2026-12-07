use std::path::Path;

use crate::http::Answer;

/// Answers a file of the web bundle under `root`, else its `index.html` for a screen's path.
pub fn file(root: &Path, path: &str) -> Answer {
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    if parts.iter().any(|part| part.starts_with('.') || part.contains('\\')) {
        return Answer::text(404, "no such file");
    }
    let wanted = parts.iter().fold(root.to_path_buf(), |path, part| path.join(part));
    let found = if wanted.is_file() {
        wanted
    } else {
        root.join("index.html")
    };
    match std::fs::read(&found) {
        Ok(body) => Answer {
            status: 200,
            kind: kind(&found),
            body,
        },
        Err(_) => Answer::text(404, "no such file"),
    }
}

fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// The banner every page of the public demo shows.
pub const BANNER: &str = r#"<div role="alert" style="background:#b00020;color:#fff;padding:8px;text-align:center;font:600 14px/1.4 system-ui,sans-serif">Public demo, do not enter real data</div>"#;

/// Puts the demo banner at the top of a page's body; leaves an answer that is not a page as it is.
pub fn banner(mut answer: Answer) -> Answer {
    if !answer.kind.starts_with("text/html") {
        return answer;
    }
    let at = answer
        .body
        .windows(5)
        .position(|tag| tag.eq_ignore_ascii_case(b"<body"))
        .and_then(|start| {
            let rest = answer.body.get(start..)?;
            rest.iter().position(|byte| *byte == b'>').map(|end| start + end + 1)
        })
        .unwrap_or(0);
    answer.body.splice(at..at, BANNER.bytes());
    answer
}

/// The page "Try it" answers once the public demo holds its most sandbox orgs.
pub const FULL: &str = "<!doctype html><html><head><title>The demo is full</title></head><body><h1>The demo is full</h1><p>Every sandbox of the public demo is taken right now. They are wiped every night, so please try again tomorrow.</p></body></html>";

/// The demo-is-full page as an answer.
pub fn full() -> Answer {
    Answer {
        status: 503,
        kind: "text/html; charset=utf-8",
        body: FULL.as_bytes().to_vec(),
    }
}
