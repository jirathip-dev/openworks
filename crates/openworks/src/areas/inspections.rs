use openworks_core::{
    Answered, Call, Declaration, Fail, INSPECTION_REPORT, InspectionStatus, InspectionStep, Mount, Reach, Record, Row,
    Takes, Tx, Value, Who, Word,
};
use openworks_db::deliveries::FILE;
use openworks_db::inspections::{
    ADD_ITEM, ADD_PHOTO, ANSWER as ANSWER_SQL, CLEAR_ITEMS, CLEAR_PHOTOS, DISCARD as DISCARD_SQL, FINISH as FINISH_SQL,
    GET as GET_SQL, INSPECTOR, ITEM, ITEMS as ITEMS_SQL, LIST as LIST_SQL, PHOTOS as PHOTOS_SQL, START as START_SQL,
    TEMPLATE, TOUCH,
};
use openworks_db::{attachments, jobs, orgs, photos as marks, projects, series, sites};

use crate::clients::{changed, lines, org};
use crate::inspection_templates::item;
use crate::projects::{first, plain, reaching, records, text};
use crate::router::print::{Field, Fields, fits, json, moment, render, shown};
use crate::{Period, Series};

const NUMBERS: Series = Series {
    key: "inspections",
    pattern: "INS-{period}-{n}",
    period: Period::Year,
};

/// Starts an inspection from `site` or `job`, its id and a template's id or a pack checklist's key, a line each, copying its items in; the caller is its inspector; answers its id.
pub const START: Declaration = openworks_core::create!(
    "start",
    needs: Write,
    queries: [sites::GET, jobs::GET, TEMPLATE, series::NEXT, orgs::UTC_OFFSET, START_SQL, ADD_ITEM],
    start,
);

/// Lists the inspections on the body's `site` or `job` and its id by start, as records of kind `inspections`.
pub const LIST: Declaration =
    openworks_core::list!("list", needs: Read, record: "inspections", queries: [LIST_SQL], list);

/// Reads the inspection with the body's id, as a record of kind `inspections`.
pub const GET: Declaration = openworks_core::list!("get", needs: Read, record: "inspections", queries: [GET_SQL], get);

/// Lists the items of the inspection with the body's id by line, as records of kind `inspection_items`.
pub const ITEMS: Declaration = openworks_core::list!(
    "items",
    needs: Read,
    record: "inspection_items",
    queries: [GET_SQL, ITEMS_SQL],
    items,
);

/// Answers an item from the inspection's `id`, the item key, the answer and a note, a line each; the packs' checks run on it; answers its flag, empty when fine.
pub const ANSWER: Declaration =
    openworks_core::write!("answer", needs: Write, queries: [GET_SQL, ITEM, ANSWER_SQL, TOUCH], answer);

/// Lists the photos of the inspection with the body's id, as records of kind `inspection_photos` with their item, name and size; never their content.
pub const PHOTOS: Declaration = openworks_core::list!(
    "photos",
    needs: Read,
    record: "inspection_photos",
    queries: [GET_SQL, PHOTOS_SQL],
    photos,
);

/// Stores a photo of an item through the host's files; the body is the inspection id, the item key, the name, then the content, a line each; answers the file's id.
pub const PHOTO_ADD: Declaration = openworks_core::create!(
    "photo-add",
    needs: Write,
    queries: [GET_SQL, ITEM, attachments::ADD, ADD_PHOTO, TOUCH],
    photo_add,
)
.by_hand();

/// Finishes a started inspection from its `id` and its inspector's signature file lines, once every item is answered; it never changes after; answers its id.
pub const FINISH: Declaration = openworks_core::write!(
    "finish",
    needs: Write,
    queries: [GET_SQL, FILE, ITEMS_SQL, FINISH_SQL],
    finish,
)
.by_hand();

/// Discards the started inspection with the body's id; its stored files stay; answers its id.
pub const DISCARD: Declaration = openworks_core::write!(
    "discard",
    needs: Write,
    queries: [GET_SQL, CLEAR_PHOTOS, CLEAR_ITEMS, DISCARD_SQL],
    discard,
)
.by_hand();

/// Prints the inspection with the body's id as plain text from the core's template.
pub const PRINT: Declaration = openworks_core::read!(
    "print",
    needs: Read,
    queries: [GET_SQL, sites::GET, jobs::GET, projects::GET, INSPECTOR, ITEMS_SQL, PHOTOS_SQL, marks::MARKS, FILE],
    print,
);

/// Stores the PDF report of the finished inspection of the `id` line under the org's letterhead, from the core's template or the pack print named on the next line; answers the PDF's file id.
pub const REPORT: Declaration = openworks_core::write!(
    "report",
    needs: Read,
    queries: [
        GET_SQL, sites::GET, jobs::GET, projects::GET, INSPECTOR, ITEMS_SQL, PHOTOS_SQL, marks::MARKS, FILE, orgs::LETTERHEAD,
        attachments::ADD,
    ],
    report_pdf,
)
.by_hand();

const TEXT: &str = include_str!("../../templates/inspection_report.txt");

const PDF: &str = include_str!("../../templates/inspection_report.typ");

const FIELDS: [&str; 12] = [
    "number",
    "site_id",
    "job_id",
    "template_key",
    "template_name",
    "template_version",
    "inspector",
    "status",
    "started_at",
    "finished_at",
    "signature",
    "version",
];

const ITEM_FIELDS: [&str; 8] = ["line", "kind", "label", "guidance", "answer", "note", "flag", "photos"];

const NUMBER: usize = 1;
const SITE: usize = 2;
const JOB: usize = 3;
const TEMPLATE_KEY: usize = 4;
const TEMPLATE_NAME: usize = 5;
const TEMPLATE_VERSION: usize = 6;
const INSPECTOR_ID: usize = 7;
const STATUS: usize = 8;
const STARTED_AT: usize = 9;
const FINISHED_AT: usize = 10;
const SIGNATURE: usize = 11;

fn start(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [on, place, from] = lines(call.body)?;
    let (site, job) = match on {
        "site" => {
            first(tx.run(sites::GET, &[org(who), text(place)])?)?;
            (text(place), Value::Null)
        }
        "job" => {
            crate::jobs::job(who, tx, place, Word::Write)?;
            (Value::Null, text(place))
        }
        _ => return Err(Fail::Invalid("an inspection is on a site or a job".to_owned())),
    };
    let (name, version, items) = copied(call, tx, from)?;
    let id = (call.fresh)().0;
    let number = NUMBERS.next(call, tx)?;
    let params = [
        org(who),
        text(&id),
        text(&number),
        site,
        job,
        text(from),
        text(&name),
        version,
        text(&who.person.0),
        Value::Int(call.at),
    ];
    changed(tx.run(START_SQL, &params)?)?;
    for (line, [key, kind, label, guidance]) in (1..).zip(&items) {
        tx.run(
            ADD_ITEM,
            &[
                org(who),
                text(&id),
                text(key),
                Value::Int(line),
                text(kind),
                text(label),
                text(guidance),
            ],
        )?;
    }
    Ok(id)
}

fn copied(call: &Call, tx: &mut dyn Tx, from: &str) -> Result<(String, Value, Vec<[String; 4]>), Fail> {
    if let Some(checklist) = call.inspecting.checklist(from) {
        let items = checklist
            .items
            .iter()
            .map(|item| [item.key, item.kind, item.label, item.guidance].map(str::to_owned))
            .collect();
        return Ok((checklist.name.to_owned(), Value::Int(checklist.version), items));
    }
    let row = first(tx.run(TEMPLATE, &[org(call.who), text(from)])?)
        .map_err(|_| Fail::Invalid(format!("no template {from}")))?;
    let items = plain(row.get(3))
        .lines()
        .map(|line| item(line).map(str::to_owned))
        .collect();
    Ok((plain(row.get(1)), row.get(2).cloned().unwrap_or(Value::Null), items))
}

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let [on, place] = lines(body)?;
    let (site, job) = match on {
        "site" => (text(place), Value::Null),
        "job" => (Value::Null, text(place)),
        _ => return Err(Fail::Invalid("inspections are listed on a site or a job".to_owned())),
    };
    records(
        tx.run(LIST_SQL, &[org(who), site, job, reaching(who, Word::Read)?])?,
        &FIELDS,
    )
}

fn get(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    Ok(vec![crate::projects::record(
        reached(who, tx, body.trim(), Word::Read)?,
        &FIELDS,
    )?])
}

fn items(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    reached(who, tx, id, Word::Read)?;
    records(tx.run(ITEMS_SQL, &[org(who), text(id)])?, &ITEM_FIELDS)
}

fn answer(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [id, key, typed, note] = lines(call.body)?;
    let inspection = started(who, tx, id, InspectionStep::Answer)?;
    let kind = plain(
        first(tx.run(ITEM, &[org(who), text(id), text(key)])?)
            .map_err(|_| no_item(id, key))?
            .first(),
    );
    let kind = call
        .inspecting
        .kind(&kind)
        .ok_or_else(|| Fail::Invalid(format!("no item kind {kind} any more")))?;
    let answered = Answered {
        checklist: &plain(inspection.get(TEMPLATE_KEY)),
        item: key,
        kind: kind.key,
        answer: kind.takes.read(typed).map_err(Fail::Invalid)?,
        note,
    };
    let flag = call.inspecting.check(&answered).map_err(Fail::Invalid)?;
    let params = [
        org(who),
        text(id),
        text(key),
        text(typed),
        text(note),
        text(&flag),
        Value::Int(call.at),
    ];
    changed(tx.run(ANSWER_SQL, &params)?)?;
    changed(tx.run(TOUCH, &[org(who), text(id)])?)?;
    Ok(flag)
}

fn photos(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    reached(who, tx, id, Word::Read)?;
    records(
        tx.run(PHOTOS_SQL, &[org(who), text(id)])?,
        &["item_key", "name", "size"],
    )
}

fn photo_add(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut parts = call.body.splitn(4, '\n');
    let (Some(id), Some(key), Some(name), Some(content)) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Fail::Invalid(
            "a photo needs an inspection, an item, a name and its content".to_owned(),
        ));
    };
    let (id, key) = (id.trim(), key.trim());
    started(who, tx, id, InspectionStep::Answer)?;
    first(tx.run(ITEM, &[org(who), text(id), text(key)])?).map_err(|_| no_item(id, key))?;
    let file = crate::files::store(call, tx, &format!("inspections/{id}"), name.trim(), content.as_bytes())?;
    tx.run(ADD_PHOTO, &[org(who), text(&file), text(id), text(key)])?;
    changed(tx.run(TOUCH, &[org(who), text(id)])?)?;
    Ok(file)
}

fn finish(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [id, signature] = lines(call.body)?;
    let inspection = started(who, tx, id, InspectionStep::Finish)?;
    if plain(inspection.get(INSPECTOR_ID)) != who.person.0 {
        return Err(Fail::Invalid(format!("only its inspector finishes inspection {id}")));
    }
    if signature.is_empty() {
        return Err(Fail::Invalid("an inspection is finished with a signature".to_owned()));
    }
    first(tx.run(FILE, &[org(who), text(signature)])?).map_err(|_| Fail::Invalid(format!("no file {signature}")))?;
    for row in tx.run(ITEMS_SQL, &[org(who), text(id)])? {
        let takes = call
            .inspecting
            .kind(&plain(row.get(2)))
            .map_or(Takes::Text, |kind| kind.takes);
        let photos = match row.get(8) {
            Some(Value::Int(photos)) => *photos,
            _ => 0,
        };
        if !takes.answered(&plain(row.get(5)), photos) {
            return Err(Fail::Invalid(format!("item {} is not answered", plain(row.get(3)))));
        }
    }
    changed(tx.run(FINISH_SQL, &[org(who), text(id), text(signature), Value::Int(call.at)])?)
}

fn discard(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    let from = status(id, &reached(who, tx, id, Word::Write)?)?;
    if !from.discards() {
        return Err(Fail::Invalid(format!(
            "inspection {id} is {} and cannot be discarded",
            from.name()
        )));
    }
    tx.run(CLEAR_PHOTOS, &[org(who), text(id)])?;
    tx.run(CLEAR_ITEMS, &[org(who), text(id)])?;
    changed(tx.run(DISCARD_SQL, &[org(who), text(id)])?)
}

fn print(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    render(TEXT, &report(call.who, tx, call.body.trim())?)
}

fn report_pdf(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let [id, key] = lines(call.body)?;
    let template = if key.is_empty() {
        PDF
    } else {
        call.prints
            .iter()
            .find(|print| print.key == key && print.record == "inspections")
            .map(|print| print.template)
            .ok_or_else(|| Fail::Invalid(format!("no print {key} for inspections")))?
    };
    let row = reached(call.who, tx, id, Word::Read)?;
    if status(id, &row)? != InspectionStatus::Finished {
        return Err(Fail::Invalid(format!(
            "inspection {id} is not finished and has no report yet"
        )));
    }
    let data = json(&report(call.who, tx, id)?);
    let printed = crate::orgs::pdf(call, tx, template, &data, &[])?;
    let name = format!("{}.pdf", plain(row.get(NUMBER)));
    crate::files::store(call, tx, &format!("inspections/{id}"), &name, &printed)
}

fn report(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Fields, Fail> {
    let row = reached(who, tx, id, Word::Read)?;
    let [site, address, job] = place(who, tx, &row)?;
    let inspector = tx
        .run(INSPECTOR, &[org(who), cell(&row, INSPECTOR_ID)])?
        .into_iter()
        .next()
        .map_or_else(String::new, |found| shown(found.first()));
    let photos = tx.run(PHOTOS_SQL, &[org(who), text(id)])?;
    let items: Vec<Row> = tx.run(ITEMS_SQL, &[org(who), text(id)])?;
    let flagged = items.iter().filter(|item| !plain(item.get(7)).is_empty()).count();
    let signed = match (row.get(SIGNATURE), row.get(FINISHED_AT)) {
        (Some(Value::Text(file)), Some(Value::Int(at))) => {
            let found = first(tx.run(FILE, &[org(who), text(file)])?)?;
            vec![vec![
                ("at", Field::Text(moment(*at))),
                (
                    "signature",
                    Field::Image {
                        name: shown(found.get(1)),
                    },
                ),
            ]]
        }
        _ => Vec::new(),
    };
    let started = match row.get(STARTED_AT) {
        Some(Value::Int(at)) => moment(*at),
        _ => String::new(),
    };
    let fields = vec![
        ("number", Field::Text(shown(row.get(NUMBER)))),
        ("status", Field::Text(shown(row.get(STATUS)))),
        ("template", Field::Text(shown(row.get(TEMPLATE_NAME)))),
        ("template_version", Field::Text(shown(row.get(TEMPLATE_VERSION)))),
        ("site", Field::Text(site)),
        ("address", Field::Text(address)),
        ("job", Field::Text(job)),
        ("inspector", Field::Text(inspector)),
        ("started", Field::Text(started)),
        ("flagged", Field::Text(flagged.to_string())),
        (
            "items",
            Field::List(
                items
                    .iter()
                    .map(|item| reported(who, tx, item, &photos))
                    .collect::<Result<_, _>>()?,
            ),
        ),
        ("signed", Field::List(signed)),
    ];
    fits(INSPECTION_REPORT, &fields)?;
    Ok(fields)
}

fn place(who: &Who, tx: &mut dyn Tx, row: &Row) -> Result<[String; 3], Fail> {
    let (mut site, mut job) = (cell(row, SITE), String::new());
    if let Some(Value::Text(id)) = row.get(JOB) {
        let found = first(tx.run(jobs::GET, &[org(who), text(id), Value::Null])?)?;
        job = shown(found.get(2));
        let project = first(tx.run(projects::GET, &[org(who), cell(&found, 1), Value::Null])?)?;
        site = cell(&project, 3);
    }
    if site == Value::Null {
        return Ok([String::new(), String::new(), job]);
    }
    let found = first(tx.run(sites::GET, &[org(who), site])?)?;
    Ok([shown(found.get(2)), shown(found.get(3)), job])
}

fn reported(who: &Who, tx: &mut dyn Tx, item: &Row, photos: &[Row]) -> Result<Fields, Fail> {
    let (note, flag) = (plain(item.get(6)), plain(item.get(7)));
    let notes = if note.is_empty() {
        Vec::new()
    } else {
        vec![vec![("note", Field::Text(note))]]
    };
    let flags = flag
        .lines()
        .map(|flag| vec![("flag", Field::Text(flag.to_owned()))])
        .collect();
    let mut pictures = Vec::new();
    for photo in photos.iter().filter(|photo| photo.get(1) == item.first()) {
        let mut picture = vec![(
            "photo",
            Field::Image {
                name: shown(photo.get(2)),
            },
        )];
        picture.extend(crate::photos::printed(who, tx, photo.first())?);
        pictures.push(picture);
    }
    Ok(vec![
        ("line", Field::Text(shown(item.get(1)))),
        ("label", Field::Text(shown(item.get(3)))),
        ("guidance", Field::Text(shown(item.get(4)))),
        ("kind", Field::Text(shown(item.get(2)))),
        ("answer", Field::Text(shown(item.get(5)))),
        ("notes", Field::List(notes)),
        ("flags", Field::List(flags)),
        ("photos", Field::List(pictures)),
    ])
}

fn cell(row: &Row, at: usize) -> Value {
    row.get(at).cloned().unwrap_or(Value::Null)
}

fn reached(who: &Who, tx: &mut dyn Tx, id: &str, word: Word) -> Result<Row, Fail> {
    first(tx.run(GET_SQL, &[org(who), text(id), reaching(who, word)?])?)
}

fn started(who: &Who, tx: &mut dyn Tx, id: &str, step: InspectionStep) -> Result<Row, Fail> {
    let row = reached(who, tx, id, Word::Write)?;
    let from = status(id, &row)?;
    from.after(step)
        .map(|_| row)
        .ok_or_else(|| Fail::Invalid(format!("inspection {id} is {} and does not change", from.name())))
}

fn status(id: &str, row: &Row) -> Result<InspectionStatus, Fail> {
    InspectionStatus::named(&plain(row.get(STATUS)))
        .ok_or_else(|| Fail::Store(format!("inspection {id} holds no status")))
}

fn no_item(id: &str, key: &str) -> Fail {
    Fail::Invalid(format!("inspection {id} has no item {key}"))
}

pub(crate) fn mount() -> Mount {
    Mount::new("/inspections", "inspections")
        .operation(&START, Reach::Org)
        .operation(&LIST, Reach::Org)
        .operation(&GET, Reach::Org)
        .operation(&ITEMS, Reach::Org)
        .operation(&ANSWER, Reach::Org)
        .operation(&PHOTOS, Reach::Org)
        .operation(&PHOTO_ADD, Reach::Org)
        .operation(&FINISH, Reach::Org)
        .operation(&DISCARD, Reach::Org)
        .operation(&PRINT, Reach::Org)
        .operation(&REPORT, Reach::Org)
}
