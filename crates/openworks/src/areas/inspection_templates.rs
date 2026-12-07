use std::collections::BTreeSet;

use openworks_core::{Call, Declaration, Fail, Id, Mount, Reach, Record, Tx, Value};
use openworks_db::inspections::{SAVE_TEMPLATE, TEMPLATES};

use crate::clients::{changed, named, org};
use crate::projects::{plain, text};
use crate::router::json;

/// Lists the org's inspection templates by name, then the packs' checklists, as a JSON page: `name`, `version`, `origin` (`org` or `pack`) and `items`, a tab-separated `key kind label guidance` line each.
pub const LIST: Declaration = openworks_core::read!("list", needs: Read, queries: [TEMPLATES], list);

/// Saves a template from `id` (empty adds one) and `name` lines, then one tab-separated `key kind label guidance` item line each; raises its version by one; answers its id.
pub const SAVE: Declaration = openworks_core::create!("save", needs: Settings, queries: [SAVE_TEMPLATE], save);

fn list(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let record = |id: String, name: Value, version: Value, origin: &str, items: Value| Record {
        id: Id(id),
        fields: vec![
            ("name", name),
            ("version", version),
            ("origin", text(origin)),
            ("items", items),
        ],
    };
    let mut records = Vec::new();
    for row in tx.run(TEMPLATES, &[org(call.who)])? {
        let mut cells = row.into_iter();
        let mut next = || cells.next().unwrap_or(Value::Null);
        let (id, name, version, items) = (next(), next(), next(), next());
        records.push(record(plain(Some(&id)), name, version, "org", items));
    }
    for checklist in &call.inspecting.checklists {
        let items: Vec<String> = checklist
            .items
            .iter()
            .map(|item| [item.key, item.kind, item.label, item.guidance].join("\t"))
            .collect();
        records.push(record(
            checklist.key.to_owned(),
            text(checklist.name),
            Value::Int(checklist.version),
            "pack",
            text(&items.join("\n")),
        ));
    }
    Ok(json::page(&records, &[]))
}

fn save(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let mut lines = call.body.split('\n').map(str::trim);
    let (id, name) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
    if call.inspecting.checklist(id).is_some() {
        return Err(Fail::Invalid(format!(
            "{id} is a pack's checklist and is not saved here"
        )));
    }
    let name = named(name)?;
    let mut keys = BTreeSet::new();
    let mut kept = Vec::new();
    for line in lines.filter(|line| !line.is_empty()) {
        let [key, kind, label, guidance] = item(line);
        if key.is_empty() || label.is_empty() {
            return Err(Fail::Invalid(format!(
                "an item is key, kind, label and guidance, tab-separated: {line}"
            )));
        }
        if call.inspecting.kind(kind).is_none() {
            return Err(Fail::Invalid(format!("no item kind {kind}")));
        }
        if !keys.insert(key) {
            return Err(Fail::Invalid(format!("item {key} is named twice")));
        }
        kept.push([key, kind, label, guidance].join("\t"));
    }
    if kept.is_empty() {
        return Err(Fail::Invalid("a template has an item at least".to_owned()));
    }
    let id = if id.is_empty() { (call.fresh)().0 } else { id.to_owned() };
    changed(tx.run(SAVE_TEMPLATE, &[org(call.who), text(&id), name, text(&kept.join("\n"))])?)
}

pub(crate) fn item(line: &str) -> [&str; 4] {
    let mut cells = line.split('\t').map(str::trim);
    std::array::from_fn(|_| cells.next().unwrap_or(""))
}

pub(crate) fn mount() -> Mount {
    Mount::new("/inspection-templates", "inspection_templates")
        .operation(&LIST, Reach::Org)
        .operation(&SAVE, Reach::Org)
}
