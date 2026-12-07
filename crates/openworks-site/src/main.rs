use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use blocks::site::{self, Head, Look, Site};
use blocks::theme::PerMode;
use blocks::{Built, guard};
use serde_json::{Value, json};

const HERO: &str = include_str!("../hero.json");
const LIGHT: &str = include_str!("../../../docs/design/default-screens/openworks-light.json");
const DARK: &str = include_str!("../../../docs/design/default-screens/openworks-dark.json");
const STYLE: &str = include_str!("../../../docs/design/default-screens/openworks-style.json");
const SHOTS: [(&str, &[u8]); 2] = [
    ("projects.png", include_bytes!("../shots/projects.png")),
    ("crew.png", include_bytes!("../shots/crew.png")),
];

fn main() -> Result<(), Box<dyn Error>> {
    let out = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from("public"), PathBuf::from);
    write(&out)
}

fn write(out: &Path) -> Result<(), Box<dyn Error>> {
    let screen = Built::new(serde_json::from_str(HERO)?);
    let seen = guard::lint(&screen, &[]);
    if !seen.is_empty() {
        return Err(format!("the hero page fails the Blocks guard: {seen:?}").into());
    }
    let page = site::page(
        &screen,
        &Site {
            head: Head {
                title: "openworks: open work management for crews in the field",
                description: "Plan jobs, crews and equipment, write daily reports on site and approve them. Try the demo or run your own.",
                canonical: "https://guyjrt.gitlab.io/openworks/",
                image: None,
                lang: "en",
            },
            look: &look()?,
            css: &["blocks.css"],
            action: "",
            live: None,
        },
    );
    fs::create_dir_all(out.join("shots"))?;
    fs::write(out.join("index.html"), page + "\n")?;
    fs::write(out.join("blocks.css"), blocks::web::CSS)?;
    for (name, png) in SHOTS {
        fs::write(out.join("shots").join(name), png)?;
    }
    Ok(())
}

fn look() -> Result<Look, Box<dyn Error>> {
    let mut style: Value = serde_json::from_str(STYLE)?;
    if let Some(fields) = style.as_object_mut() {
        fields.remove("buttons");
        fields.insert("format".to_owned(), json!(2));
        fields.insert("labels".to_owned(), json!({}));
    }
    Ok(Look {
        schemes: PerMode {
            light: serde_json::from_str(LIGHT)?,
            dark: serde_json::from_str(DARK)?,
        },
        style: serde_json::from_value(style)?,
    })
}
