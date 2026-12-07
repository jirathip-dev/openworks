use std::error::Error;
use std::fmt::Write;

mod collect;

fn main() -> Result<(), Box<dyn Error>> {
    let areas = collect::folder("src/areas", "rs")?;
    let mut collected = String::new();
    for area in &areas {
        writeln!(collected, "#[path = {:?}]\nmod {};", area.path, area.stem)?;
    }
    let mounts: Vec<String> = areas.iter().map(|area| format!("{}::mount", area.stem)).collect();
    writeln!(
        collected,
        "const AREAS: &[fn() -> openworks_core::Mount] = &[{}];",
        mounts.join(", ")
    )?;
    let apps = collect::folder("src/apps", "rs")?;
    collected.push_str("mod apps {\n");
    for app in &apps {
        writeln!(collected, "#[path = {:?}]\npub(crate) mod {};", app.path, app.stem)?;
    }
    collected.push_str("}\n");
    let listed: Vec<String> = apps.iter().map(|app| format!("apps::{}::APP", app.stem)).collect();
    writeln!(
        collected,
        "const APPS: &[openworks_core::App] = &[{}];",
        listed.join(", ")
    )?;
    collect::emit(&collected)
}
