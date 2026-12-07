use openworks_core::{App, Mount};

use super::Refused;
use super::json::text;

/// What a read under an app's path gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Served {
    File { kind: &'static str, body: Vec<u8> },
    Page { head: String },
    Moved(String),
}

pub(super) fn check(apps: &[App], mounts: &[Mount]) -> Result<(), Refused> {
    for (at, app) in apps.iter().enumerate() {
        let segment = app.path.strip_prefix('/').unwrap_or_default();
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(Refused::AppPath {
                path: app.path.to_owned(),
                app: app.name.to_owned(),
            });
        }
        let earlier = apps.iter().take(at).find(|other| other.path == app.path);
        let routes = mounts.iter().find(|mount| first(mount.prefix()) == segment);
        let with = match (earlier, routes) {
            (Some(other), _) => format!("the app {}", other.name),
            (None, Some(mount)) => format!("the routes under {}", mount.prefix()),
            (None, None) => continue,
        };
        return Err(Refused::AppClash {
            path: app.path.to_owned(),
            app: app.name.to_owned(),
            with,
        });
    }
    Ok(())
}

pub(super) fn serve(apps: &[App], path: &str) -> Option<Served> {
    let (app, rest) = apps.iter().find_map(|app| {
        let rest = path.strip_prefix(app.path)?;
        (rest.is_empty() || rest.starts_with('/')).then_some((app, rest))
    })?;
    let png = |body: &[u8]| Served::File {
        kind: "image/png",
        body: body.to_vec(),
    };
    Some(match rest {
        "" => Served::Moved(format!("{}/", app.path)),
        "/manifest.webmanifest" => Served::File {
            kind: "application/manifest+json",
            body: manifest(app).into_bytes(),
        },
        "/icon-192.png" => png(app.icons.small),
        "/icon-512.png" => png(app.icons.large),
        "/icon-maskable.png" => png(app.icons.maskable),
        _ => Served::Page { head: head(app) },
    })
}

fn first(prefix: &str) -> &str {
    prefix.trim_start_matches('/').split('/').next().unwrap_or_default()
}

fn manifest(app: &App) -> String {
    let at = format!("{}/", app.path);
    let icon = |file: &str, sizes: &str, purpose: &str| {
        format!(
            r#"{{"src":{},"sizes":"{sizes}","type":"image/png","purpose":"{purpose}"}}"#,
            text(&format!("{at}{file}"))
        )
    };
    format!(
        r#"{{"id":{at},"name":{},"short_name":{},"start_url":{at},"scope":{at},"display":"standalone","icons":[{},{},{}]}}"#,
        text(app.name),
        text(app.short_name),
        icon("icon-192.png", "192x192", "any"),
        icon("icon-512.png", "512x512", "any"),
        icon("icon-maskable.png", "512x512", "maskable"),
        at = text(&at),
    )
}

fn head(app: &App) -> String {
    format!(
        r#"<link rel="manifest" href="{path}/manifest.webmanifest"><link rel="apple-touch-icon" href="{path}/icon-192.png"><meta name="apple-mobile-web-app-title" content="{}"><meta name="openworks-entry" content="{}">"#,
        escaped(app.short_name),
        escaped(app.entry),
        path = app.path,
    )
}

fn escaped(text: &str) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut out, c| {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
        out
    })
}
