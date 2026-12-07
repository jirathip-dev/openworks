use openworks_core::{Call, Declaration, Fail, Mount, Reach, Record, Row, Tx, Value, Who};
use openworks_db::photos::{ADD, MARK, MARKS as MARKS_SQL, MOVE as MOVE_SQL, PHOTO, REMOVE as REMOVE_SQL, SET_AFTER};

use crate::clients::{changed, org};
use crate::projects::{plain, records, text};
use crate::router::print::{Field, Fields, shown};

/// Lists the marks on the photo with the body's id, oldest first, as records of kind `photo_marks`: kind, where it starts and ends in ten-thousandths of the photo, the note's text, its author, the author's name, when it was made and 1 when the caller is its author.
pub const MARKS: Declaration =
    openworks_core::list!("marks", needs: Read, record: "photo_marks", queries: [PHOTO, MARKS_SQL], marks);

/// Reads the photos with the body's ids, one a line, as records of kind `photo_counts`: how many marks each has, its after, the photo it is the after of, and 1 when it belongs to a signed inspection.
pub const COUNTS: Declaration =
    openworks_core::list!("counts", needs: Read, record: "photo_counts", queries: [PHOTO], counts);

/// Adds the caller's mark on a photo from a body of the photo's id, the kind (`arrow`, `ellipse` or `text`), where it starts and where it ends as `x y` in 0 to 1, then a note's text, a line each; a note has no end, the others no text; answers its id.
pub const MARK_ADD: Declaration = openworks_core::create!("mark", needs: Write, queries: [PHOTO, ADD], mark_add);

/// Moves one of the caller's marks from a body of its id, where it starts and where it ends, a line each.
pub const MARK_MOVE: Declaration =
    openworks_core::write!("move", needs: Write, queries: [MARK, PHOTO, MOVE_SQL], mark_move);

/// Removes the caller's mark with the body's id.
pub const MARK_REMOVE: Declaration =
    openworks_core::write!("remove", needs: Write, queries: [MARK, PHOTO, REMOVE_SQL], mark_remove);

/// Sets a photo's after from a body of the photo's id and the stored after's id, a line each, replacing an earlier after; answers the photo's id.
pub const AFTER: Declaration = openworks_core::write!("after", needs: Write, queries: [PHOTO, SET_AFTER], after);

const SIGNED: usize = 4;

const KINDS: [&str; 3] = ["arrow", "ellipse", "text"];

fn photo(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Row, Fail> {
    tx.run(PHOTO, &[org(who), text(id)])?
        .into_iter()
        .next()
        .ok_or(Fail::NotFound)
}

fn markable(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<(), Fail> {
    match photo(who, tx, id)?.get(SIGNED) {
        Some(Value::Int(0)) => Ok(()),
        _ => Err(Fail::Invalid(
            "the inspection is signed: its photos' marks are read only".to_owned(),
        )),
    }
}

fn marks(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let id = body.trim();
    photo(who, tx, id)?;
    let rows = tx
        .run(MARKS_SQL, &[org(who), text(id)])?
        .into_iter()
        .map(|mut row| {
            let yours = row.get(7) == Some(&Value::Text(who.person.0.clone()));
            row.push(Value::Int(i64::from(yours)));
            row
        })
        .collect();
    records(
        rows,
        &[
            "kind", "at_x", "at_y", "to_x", "to_y", "text", "author", "name", "made_at", "yours",
        ],
    )
}

fn counts(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let mut rows = Vec::new();
    for id in body.lines().map(str::trim).filter(|id| !id.is_empty()) {
        rows.push(photo(who, tx, id)?);
    }
    records(rows, &["marks", "after", "before", "signed"])
}

pub(crate) fn printed(who: &Who, tx: &mut dyn Tx, photo: Option<&Value>) -> Result<Fields, Fail> {
    let rows = tx.run(MARKS_SQL, &[org(who), photo.cloned().unwrap_or(Value::Null)])?;
    let mut authors: Vec<String> = Vec::new();
    let marks = rows
        .iter()
        .map(|row| {
            let author = shown(row.get(8));
            if !authors.contains(&author) {
                authors.push(author.clone());
            }
            let kind = match plain(row.get(1)).as_str() {
                "arrow" => "Arrow",
                "ellipse" => "Circle",
                _ => "Note",
            };
            let said = match shown(row.get(6)) {
                note if note.is_empty() => format!("{kind} by {author}"),
                note => format!("{kind} by {author}: {note}"),
            };
            vec![("mark", Field::Text(said))]
        })
        .collect();
    let key = if authors.is_empty() {
        Vec::new()
    } else {
        vec![vec![("authors", Field::Text(authors.join(", ")))]]
    };
    Ok(vec![("marks", Field::List(marks)), ("key", Field::List(key))])
}

fn share(part: &str) -> Option<i64> {
    let (whole, fraction) = part.split_once('.').unwrap_or((part, ""));
    let digits: String = fraction.chars().chain("0000".chars()).take(4).collect();
    if !matches!(whole, "0" | "1") || !fraction.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n = whole.parse::<i64>().ok()? * 10_000 + digits.parse::<i64>().ok()?;
    (n <= 10_000).then_some(n)
}

fn place(line: &str) -> Result<[Value; 2], Fail> {
    let mut parts = line.split_whitespace().map(share);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Some(x)), Some(Some(y)), None) => Ok([Value::Int(x), Value::Int(y)]),
        _ => Err(Fail::Invalid(format!(
            "a place is `x y`, each from 0 to 1, not {line:?}"
        ))),
    }
}

fn ends(kind: &str, line: &str) -> Result<[Value; 2], Fail> {
    match (kind, line.is_empty()) {
        ("text", true) => Ok([Value::Null, Value::Null]),
        ("text", false) => Err(Fail::Invalid("a note has no end".to_owned())),
        (_, true) => Err(Fail::Invalid(format!("an {kind} needs where it ends"))),
        _ => place(line),
    }
}

fn mark_add(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut parts = call.body.splitn(5, '\n').map(str::trim);
    let [id, kind, at, to, note] = std::array::from_fn(|_| parts.next().unwrap_or(""));
    let Some(kind) = KINDS.into_iter().find(|known| *known == kind) else {
        return Err(Fail::Invalid(format!(
            "a mark is an arrow, an ellipse or a text, not {kind:?}"
        )));
    };
    if (kind == "text") == note.is_empty() {
        return Err(Fail::Invalid("a note has its text, and only a note".to_owned()));
    }
    markable(who, tx, id)?;
    let [at_x, at_y] = place(at)?;
    let [to_x, to_y] = ends(kind, to)?;
    let mark = (call.fresh)().0;
    tx.run(
        ADD,
        &[
            org(who),
            text(&mark),
            text(id),
            Value::Text(who.person.0.clone()),
            text(kind),
            at_x,
            at_y,
            to_x,
            to_y,
            text(note),
            Value::Int(call.at),
        ],
    )?;
    Ok(mark)
}

fn mine(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<String, Fail> {
    let row = tx
        .run(MARK, &[org(who), text(id)])?
        .into_iter()
        .next()
        .ok_or(Fail::NotFound)?;
    if row.get(1) != Some(&Value::Text(who.person.0.clone())) {
        return Err(Fail::Invalid("only a mark's author moves or removes it".to_owned()));
    }
    let photo = match row.first() {
        Some(Value::Text(photo)) => photo.clone(),
        _ => return Err(Fail::NotFound),
    };
    markable(who, tx, &photo)?;
    match row.get(2) {
        Some(Value::Text(kind)) => Ok(kind.clone()),
        _ => Err(Fail::NotFound),
    }
}

fn mark_move(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut parts = call.body.split('\n').map(str::trim);
    let [id, at, to] = std::array::from_fn(|_| parts.next().unwrap_or(""));
    let kind = mine(who, tx, id)?;
    let [at_x, at_y] = place(at)?;
    let [to_x, to_y] = ends(&kind, to)?;
    let person = Value::Text(who.person.0.clone());
    changed(tx.run(MOVE_SQL, &[org(who), text(id), person, at_x, at_y, to_x, to_y])?)
}

fn mark_remove(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let id = call.body.trim();
    mine(who, tx, id)?;
    changed(tx.run(REMOVE_SQL, &[org(who), text(id), Value::Text(who.person.0.clone())])?)
}

fn after(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut parts = call.body.split('\n').map(str::trim);
    let [before, shot] = std::array::from_fn(|_| parts.next().unwrap_or(""));
    if before == shot {
        return Err(Fail::Invalid("a photo is not its own after".to_owned()));
    }
    markable(who, tx, before)?;
    photo(who, tx, shot)?;
    tx.run(
        SET_AFTER,
        &[
            org(who),
            text(before),
            text(shot),
            Value::Text(who.person.0.clone()),
            Value::Int(call.at),
        ],
    )?;
    Ok(before.to_owned())
}

pub(crate) fn mount() -> Mount {
    Mount::new("/photos", "photos")
        .operation(&MARKS, Reach::Org)
        .operation(&COUNTS, Reach::Org)
        .operation(&MARK_ADD, Reach::Org)
        .operation(&MARK_MOVE, Reach::Org)
        .operation(&MARK_REMOVE, Reach::Org)
        .operation(&AFTER, Reach::Org)
}
