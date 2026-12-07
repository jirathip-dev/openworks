use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn written(name: &str) -> Result<(String, PathBuf), Box<dyn Error>> {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let run = Command::new(env!("CARGO_BIN_EXE_site")).arg(&out).status()?;
    assert!(run.success(), "site exited {run}");
    Ok((fs::read_to_string(out.join("index.html"))?, out))
}

#[test]
fn writes_a_static_page_with_every_part_and_its_shots() -> Result<(), Box<dyn Error>> {
    let (page, out) = written("parts")?;
    assert!(!page.contains("<script"), "the hero page carries no JS");
    for part in [
        "What it is",
        "href=\"https://openworks-demo.fly.dev\"",
        "Preview next release",
        "href=\"https://openworks-preview.fly.dev\"",
        "Self-host",
        "cargo install openworks-server",
        "src=\"shots/projects.png\"",
        "src=\"shots/crew.png\"",
        "href=\"blocks.css\"",
    ] {
        assert!(page.contains(part), "the page lacks {part}");
    }
    for file in ["blocks.css", "shots/projects.png", "shots/crew.png"] {
        assert!(fs::metadata(out.join(file))?.len() > 0, "{file} is empty");
    }
    Ok(())
}

#[test]
fn wears_the_apps_colours_in_light_then_dark() -> Result<(), Box<dyn Error>> {
    let (page, _) = written("colours")?;
    let theme = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/theme.ts"))?;
    let tokens: Vec<String> = theme
        .lines()
        .filter_map(|line| {
            let (name, hex) = line.trim().trim_end_matches(',').split_once(": ")?;
            let name = name.trim_matches('"');
            let hex = hex.trim_matches('"');
            (name.starts_with("--") && hex.starts_with('#')).then(|| format!("{name}:{hex}"))
        })
        .collect();
    assert_eq!(tokens.len(), 38, "web/src/theme.ts holds 19 light and 19 dark tokens");
    let mut at = 0;
    for token in &tokens {
        at += page
            .get(at..)
            .and_then(|rest| rest.find(token.as_str()))
            .ok_or(format!("the page lacks the app's {token} in order"))?;
    }
    Ok(())
}
