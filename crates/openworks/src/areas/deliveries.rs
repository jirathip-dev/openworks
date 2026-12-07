use std::collections::BTreeSet;
use std::fmt::{self, Write};

use openworks_core::{Call, Declaration, Fail, Mount, Reach, Record, Row, Tx, Value, Who, Word};
use openworks_db::deliveries::{
    ADD, ADD_PHOTO, DELIVERED as DELIVERED_SQL, DRIVER, FILE, FIND, GET as GET_SQL, LIST as LIST_SQL,
    NOT_DELIVERED as NOT_DELIVERED_SQL,
};
use openworks_db::{jobs, sites};

use crate::clients::{changed, org};
use crate::jobs::date;
use crate::projects::{first, plain, records, text};
use crate::report_print::{Field, Fields, render, shown};

/// Plans a delivery from `source`, `reference`, `site_id`, `job_id` (one at least), the driver's member email and `day` lines, then one tab-separated `what`, `how many` and `unit` line each; a source's reference is refused twice; answers its id.
pub const CREATE: Declaration = openworks_core::create!(
    "create",
    needs: Write,
    queries: [sites::GET, jobs::GET, DRIVER, ADD],
    create,
);

/// Lists the deliveries of the source in the body by day and reference, as records of kind `deliveries`.
pub const LIST: Declaration =
    openworks_core::list!("list", needs: Read, record: "deliveries", queries: [LIST_SQL], list);

/// Reads the delivery of the body's `source` and `reference` lines, as a record of kind `deliveries`.
pub const GET: Declaration = openworks_core::list!("get", needs: Read, record: "deliveries", queries: [FIND], get);

/// Marks a planned delivery delivered from its `id`, the receiver's name and their signature file lines, then one photo file a line, one at least; stores its proof PDF; answers its id.
pub const DELIVERED: Declaration = openworks_core::write!(
    "delivered",
    needs: Write,
    queries: [GET_SQL, FILE, sites::GET, jobs::GET, ADD_PHOTO, openworks_db::attachments::ADD, DELIVERED_SQL],
    delivered,
)
.by_hand();

/// Marks a planned delivery not delivered from its `id` line, for the reason on the next; answers its id.
pub const NOT_DELIVERED: Declaration = openworks_core::write!(
    "not-delivered",
    needs: Write,
    queries: [GET_SQL, NOT_DELIVERED_SQL],
    not_delivered,
);

const TEMPLATE: &str = include_str!("../../templates/delivery_proof.txt");

const FIELDS: [&str; 13] = [
    "source",
    "reference",
    "site_id",
    "job_id",
    "driver",
    "day",
    "lines",
    "status",
    "receiver",
    "signature",
    "reason",
    "done_at",
    "proof",
];

const SOURCE: usize = 1;
const REFERENCE: usize = 2;
const SITE: usize = 3;
const JOB: usize = 4;
const DRIVER_EMAIL: usize = 5;
const DAY: usize = 6;
const LINES: usize = 7;
const STATUS: usize = 8;
const SITE_NAME: usize = 2;
const JOB_NUMBER: usize = 2;

const PAGE_LINES: usize = 50;

fn create(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut parts = call.body.split('\n');
    let mut next = || parts.next().map_or("", str::trim);
    let [source, reference, site, job, driver, day] = std::array::from_fn(|_| next());
    if source.is_empty() || reference.is_empty() {
        return Err(Fail::Invalid("a delivery needs a source and a reference".to_owned()));
    }
    if site.is_empty() && job.is_empty() {
        return Err(Fail::Invalid("a delivery goes to a site or a job".to_owned()));
    }
    if !site.is_empty() {
        first(tx.run(sites::GET, &[org(who), text(site)])?)?;
    }
    if !job.is_empty() {
        crate::jobs::job(who, tx, job, Word::Write)?;
    }
    let driver = crate::address(driver)?;
    if tx.run(DRIVER, &[org(who), text(&driver)])?.is_empty() {
        return Err(Fail::Invalid(format!("{driver} is not a member")));
    }
    let day = date(day)?.to_string();
    let lines = goods(parts)?;
    let id = (call.fresh)().0;
    let params = [
        org(who),
        text(&id),
        text(source),
        text(reference),
        crate::clients::optional(site),
        crate::clients::optional(job),
        text(&driver),
        text(&day),
        text(&lines),
    ];
    changed(tx.run(ADD, &params)?).map_err(|_| Fail::Invalid(format!("{source} already has a delivery {reference}")))
}

fn goods<'a>(lines: impl Iterator<Item = &'a str>) -> Result<String, Fail> {
    let mut kept = Vec::new();
    for line in lines.map(str::trim).filter(|line| !line.is_empty()) {
        match line.split('\t').map(str::trim).collect::<Vec<_>>()[..] {
            [what, _, _] if !what.is_empty() => kept.push(line),
            _ => {
                return Err(Fail::Invalid(format!(
                    "a line is what, how many and unit, tab-separated: {line}"
                )));
            }
        }
    }
    Ok(kept.join("\n"))
}

fn list(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    records(tx.run(LIST_SQL, &[org(who), text(body.trim())])?, &FIELDS)
}

fn get(who: &Who, tx: &mut dyn Tx, body: &str) -> Result<Vec<Record>, Fail> {
    let [source, reference] = crate::clients::lines(body)?;
    let found = tx.run(FIND, &[org(who), text(source), text(reference)])?;
    crate::clients::found(records(found, &FIELDS)?)
}

fn delivered(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let mut parts = call.body.split('\n').map(str::trim);
    let (id, receiver, signature) = (
        parts.next().unwrap_or(""),
        parts.next().unwrap_or(""),
        parts.next().unwrap_or(""),
    );
    let row = planned(who, tx, id)?;
    if receiver.is_empty() || signature.is_empty() {
        return Err(Fail::Invalid(
            "delivered needs the receiver's name and signature".to_owned(),
        ));
    }
    let signed = file(who, tx, signature)?;
    let mut seen = BTreeSet::from([signature]);
    let mut photos = Vec::new();
    for photo in parts.filter(|photo| !photo.is_empty()) {
        if !seen.insert(photo) {
            return Err(Fail::Invalid(format!("file {photo} is named twice")));
        }
        photos.push(file(who, tx, photo)?);
        tx.run(ADD_PHOTO, &[org(who), text(photo), text(id)])?;
    }
    if photos.is_empty() {
        return Err(Fail::Invalid("delivered needs a photo".to_owned()));
    }
    let printed = proof(who, tx, &row, receiver, &signed, &photos, call.at)?;
    let reference = plain(row.get(REFERENCE));
    let pdf = crate::files::store(
        call,
        tx,
        &format!("deliveries/{id}"),
        &format!("{reference}.pdf"),
        &pdf(&printed).map_err(|_| Fail::Store("the proof PDF did not write".to_owned()))?,
    )?;
    let params = [
        org(who),
        text(id),
        text(receiver),
        text(signature),
        Value::Int(call.at),
        text(&pdf),
    ];
    changed(tx.run(DELIVERED_SQL, &params)?)
}

fn not_delivered(call: &Call, tx: &mut dyn Tx) -> Result<String, Fail> {
    let who = call.who;
    let [id, reason] = crate::clients::lines(call.body)?;
    planned(who, tx, id)?;
    if reason.is_empty() {
        return Err(Fail::Invalid("not delivered needs a reason".to_owned()));
    }
    changed(tx.run(
        NOT_DELIVERED_SQL,
        &[org(who), text(id), text(reason), Value::Int(call.at)],
    )?)
}

fn planned(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Row, Fail> {
    let row = first(tx.run(GET_SQL, &[org(who), text(id)])?)?;
    let status = plain(row.get(STATUS));
    if status == "planned" {
        Ok(row)
    } else {
        Err(Fail::Invalid(format!("delivery {id} is {status} and read-only")))
    }
}

fn file(who: &Who, tx: &mut dyn Tx, id: &str) -> Result<Row, Fail> {
    first(tx.run(FILE, &[org(who), text(id)])?).map_err(|_| Fail::Invalid(format!("no file {id}")))
}

fn proof(
    who: &Who,
    tx: &mut dyn Tx,
    row: &Row,
    receiver: &str,
    signed: &Row,
    photos: &[Row],
    at: i64,
) -> Result<String, Fail> {
    let site = match row.get(SITE) {
        Some(Value::Text(site)) => shown(first(tx.run(sites::GET, &[org(who), text(site)])?)?.get(SITE_NAME)),
        _ => String::new(),
    };
    let job = match row.get(JOB) {
        Some(Value::Text(job)) => shown(crate::jobs::job(who, tx, job, Word::Read)?.get(JOB_NUMBER)),
        _ => String::new(),
    };
    let lines = plain(row.get(LINES))
        .lines()
        .map(|line| {
            let mut cells = line.split('\t').map(|cell| Field::Text(cell.trim().to_owned()));
            ["what", "quantity", "unit"]
                .into_iter()
                .map(|name| (name, cells.next().unwrap_or(Field::Text(String::new()))))
                .collect()
        })
        .collect();
    let photos = photos
        .iter()
        .map(|photo| {
            vec![
                ("name", Field::Text(shown(photo.get(1)))),
                ("size", Field::Text(shown(photo.get(2)))),
            ]
        })
        .collect();
    let fields: Fields = vec![
        ("reference", Field::Text(shown(row.get(REFERENCE)))),
        ("source", Field::Text(shown(row.get(SOURCE)))),
        ("site", Field::Text(site)),
        ("job", Field::Text(job)),
        ("day", Field::Text(shown(row.get(DAY)))),
        ("driver", Field::Text(shown(row.get(DRIVER_EMAIL)))),
        ("lines", Field::List(lines)),
        ("receiver", Field::Text(receiver.to_owned())),
        ("time", Field::Text(moment(at))),
        ("signature", Field::Text(shown(signed.get(1)))),
        ("photos", Field::List(photos)),
    ];
    render(TEMPLATE, &fields)
}

fn moment(ms: i64) -> String {
    let seconds = ms.div_euclid(1000);
    let (days, clock) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        clock / 3600,
        clock % 3600 / 60
    )
}

fn pdf(printed: &str) -> Result<Vec<u8>, fmt::Error> {
    let lines: Vec<String> = printed.lines().map(escaped).collect();
    let pages: Vec<&[String]> = if lines.is_empty() {
        vec![&[]]
    } else {
        lines.chunks(PAGE_LINES).collect()
    };
    let kids: Vec<String> = (0..pages.len()).map(|at| format!("{} 0 R", 4 + 2 * at)).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_owned(),
    ];
    for (at, page) in pages.iter().enumerate() {
        let mut stream = String::from("BT /F1 11 Tf 14 TL 50 800 Td\n");
        for line in *page {
            writeln!(stream, "({line}) Tj T*")?;
        }
        stream.push_str("ET");
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * at
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (at, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        write!(out, "{} 0 obj\n{object}\nendobj\n", at + 1)?;
    }
    let xref = out.len();
    write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1)?;
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ")?;
    }
    write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    )?;
    Ok(out.into_bytes())
}

fn escaped(line: &str) -> String {
    line.chars()
        .map(|c| match c {
            '\\' | '(' | ')' => format!("\\{c}"),
            ' '..='~' => c.to_string(),
            _ => "?".to_owned(),
        })
        .collect()
}

pub(crate) fn mount() -> Mount {
    Mount::new("/deliveries", "deliveries")
        .operation(&CREATE, Reach::Org)
        .operation(&LIST, Reach::Org)
        .operation(&GET, Reach::Org)
        .operation(&DELIVERED, Reach::Org)
        .operation(&NOT_DELIVERED, Reach::Org)
}
