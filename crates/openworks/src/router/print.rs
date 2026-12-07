use openworks_core::{Fail, Row, Shape, Value};

pub(crate) enum Field {
    Text(String),
    Image { name: String },
    List(Vec<Fields>),
}

pub(crate) type Fields = Vec<(&'static str, Field)>;

pub(crate) fn items(rows: &[Row], mut item: impl FnMut(&Row) -> Vec<(&'static str, String)>) -> Vec<Fields> {
    rows.iter()
        .map(|row| {
            item(row)
                .into_iter()
                .map(|(name, value)| (name, Field::Text(value)))
                .collect()
        })
        .collect()
}

pub(crate) fn render(template: &str, fields: &Fields) -> Result<String, Fail> {
    let broken = |tag: &str| Fail::Store(format!("the print template has no field {tag}"));
    let mut printed = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("{{") {
        printed.push_str(before);
        let (tag, after) = after.split_once("}}").ok_or_else(|| broken(after))?;
        let name = tag.strip_prefix('#').unwrap_or(tag);
        let field = fields.iter().find(|(key, _)| *key == name).map(|(_, field)| field);
        rest = match field {
            Some(Field::Text(value) | Field::Image { name: value }) if name == tag => {
                printed.push_str(value);
                after
            }
            Some(Field::List(items)) if name != tag => {
                let (inner, after) = after
                    .split_once(&format!("{{{{/{name}}}}}"))
                    .ok_or_else(|| broken(tag))?;
                for item in items {
                    printed.push_str(&render(inner, item)?);
                }
                after
            }
            _ => return Err(broken(tag)),
        };
    }
    printed.push_str(rest);
    Ok(printed)
}

pub(crate) fn fits(shape: &[(&str, Shape)], fields: &Fields) -> Result<(), Fail> {
    for (name, field) in fields {
        let declared = shape.iter().find(|(key, _)| key == name).map(|(_, shape)| shape);
        match (declared, field) {
            (Some(Shape::Text), Field::Text(_)) | (Some(Shape::Image), Field::Image { .. }) => {}
            (Some(Shape::List(inner)), Field::List(items)) => {
                for item in items {
                    fits(inner, item)?;
                }
            }
            _ => return Err(Fail::Store(format!("the print's data shape has no field {name}"))),
        }
    }
    Ok(())
}

pub(crate) fn shown(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(text)) => text.clone(),
        Some(Value::Int(int)) => int.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn moment(ms: i64) -> String {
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

pub(crate) fn json(fields: &Fields) -> serde_json::Value {
    fields
        .iter()
        .map(|(name, field)| {
            let value = match field {
                Field::Text(text) | Field::Image { name: text } => serde_json::Value::from(text.as_str()),
                Field::List(items) => items.iter().map(json).collect(),
            };
            ((*name).to_owned(), value)
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}
