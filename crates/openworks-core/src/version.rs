use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::Id;

const IN_PART: &str = "%/\t\n\r";
const IN_VALUE: &str = "%\n\r";

/// A record's full values at one version: every field by name, in order; a field that is not there is null.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields(BTreeMap<String, String>);

impl Fields {
    /// The fields a stored document holds, if it is one.
    pub fn parse(document: &str) -> Option<Self> {
        let mut fields = BTreeMap::new();
        for line in document.split('\n').filter(|line| !line.is_empty()) {
            let (name, value) = line.split_once('\t')?;
            fields.insert(name.to_owned(), unescape(value)?);
        }
        Some(Self(fields))
    }

    /// Adds a field from its name's parts and its value.
    pub fn set(&mut self, parts: &[&str], value: &str) {
        self.0.insert(named(parts), value.to_owned());
    }

    /// The value of the field named by these parts.
    pub fn at(&self, parts: &[&str]) -> Option<&str> {
        self.get(&named(parts))
    }

    /// The value of the field with this name.
    pub fn get(&self, field: &str) -> Option<&str> {
        self.0.get(field).map(String::as_str)
    }

    /// Every field whose name starts with this part, as its other parts and its value.
    pub fn rows(&self, what: &str) -> Vec<(Vec<String>, &str)> {
        self.0
            .iter()
            .filter_map(|(name, value)| {
                let parts = name.split('/').map(unescape).collect::<Option<Vec<String>>>()?;
                let (first, rest) = parts.split_first()?;
                (first == what).then(|| (rest.to_vec(), value.as_str()))
            })
            .collect()
    }

    /// The same fields but those whose name starts with one of these parts.
    #[must_use]
    pub fn without(&self, parts: &[&str]) -> Self {
        let kept = self
            .0
            .iter()
            .filter(|(name, _)| !parts.contains(&name.split('/').next().unwrap_or_default()))
            .map(|(name, value)| (name.clone(), value.clone()));
        Self(kept.collect())
    }
}

impl fmt::Display for Fields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, value) in &self.0 {
            writeln!(f, "{name}\t{}", escape(value, IN_VALUE))?;
        }
        Ok(())
    }
}

/// One field whose value differs between two versions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
}

/// Every field whose value differs, by name.
pub fn diff(old: &Fields, new: &Fields) -> Vec<Changed> {
    let names: BTreeSet<&String> = old.0.keys().chain(new.0.keys()).collect();
    names
        .into_iter()
        .filter_map(|name| {
            let (was, is) = (old.0.get(name), new.0.get(name));
            (was != is).then(|| Changed {
                field: name.clone(),
                old: was.cloned(),
                new: is.cloned(),
            })
        })
        .collect()
}

/// One version a write kept, as a hook sees it; `prior` is empty for a record just created.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub record: &'static str,
    pub id: Id,
    pub number: i64,
    pub prior: Fields,
    pub fields: Fields,
}

fn named(parts: &[&str]) -> String {
    let name: Vec<String> = parts.iter().map(|part| escape(part, IN_PART)).collect();
    name.join("/")
}

fn escape(text: &str, special: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if special.contains(c) {
            escaped.push('%');
            for digit in [u32::from(c) >> 4, u32::from(c) & 15] {
                escaped.push(char::from_digit(digit, 16).unwrap_or('0').to_ascii_uppercase());
            }
        } else {
            escaped.push(c);
        }
    }
    escaped
}

fn unescape(text: &str) -> Option<String> {
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        plain.push_str(before);
        let code = u8::from_str_radix(after.get(..2)?, 16).ok()?;
        plain.push(char::from(code));
        rest = after.get(2..)?;
    }
    plain.push_str(rest);
    Some(plain)
}
