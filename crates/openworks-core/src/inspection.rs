use crate::Shape;

/// Where an inspection is in its life; the inspection rules read only this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InspectionStatus {
    Started,
    Finished,
}

/// What can happen to an inspection short of discarding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InspectionStep {
    Answer,
    Finish,
}

impl InspectionStatus {
    /// The status as it is stored and read.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Finished => "finished",
        }
    }

    /// The status with this name.
    pub fn named(name: &str) -> Option<Self> {
        [Self::Started, Self::Finished]
            .into_iter()
            .find(|status| status.name() == name)
    }

    /// Started takes an answer and stays, or finishes; finished takes neither.
    pub const fn after(self, step: InspectionStep) -> Option<Self> {
        match (self, step) {
            (Self::Started, InspectionStep::Answer) => Some(Self::Started),
            (Self::Started, InspectionStep::Finish) => Some(Self::Finished),
            (Self::Finished, _) => None,
        }
    }

    /// Only a started inspection may be discarded.
    pub const fn discards(self) -> bool {
        matches!(self, Self::Started)
    }
}

/// What an answer to an item of a kind looks like; a screen draws an item from this alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Choice(&'static [&'static str]),
    Number,
    Text,
    Photo,
}

/// An item kind: its key and the answer it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemKind {
    pub key: &'static str,
    pub takes: Takes,
}

/// The core's item kinds.
pub const KINDS: &[ItemKind] = &[
    ItemKind {
        key: "pass_fail",
        takes: Takes::Choice(&["pass", "fail", "na"]),
    },
    ItemKind {
        key: "number",
        takes: Takes::Number,
    },
    ItemKind {
        key: "text",
        takes: Takes::Text,
    },
    ItemKind {
        key: "photo",
        takes: Takes::Photo,
    },
];

/// An answer as typed, read for its kind; `None` clears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer<'a> {
    None,
    Choice(&'a str),
    Number(f64),
    Text(&'a str),
}

impl Takes {
    /// Reads an answer: a choice is one of the options, a number a plain decimal, a photo item takes none; else why not.
    pub fn read<'a>(&self, text: &'a str) -> Result<Answer<'a>, String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Answer::None);
        }
        match self {
            Self::Choice(options) if options.contains(&text) => Ok(Answer::Choice(text)),
            Self::Choice(options) => Err(format!("the answer is one of {}, not {text}", options.join(", "))),
            Self::Number => decimal(text)
                .then(|| text.parse().ok())
                .flatten()
                .map(Answer::Number)
                .ok_or_else(|| format!("not a plain decimal number: {text}")),
            Self::Text => Ok(Answer::Text(text)),
            Self::Photo => Err("a photo item is answered with a photo".to_owned()),
        }
    }

    /// Whether an item is answered: a photo item by a photo, any other by its answer.
    pub fn answered(&self, answer: &str, photos: i64) -> bool {
        match self {
            Self::Photo => photos > 0,
            _ => !answer.trim().is_empty(),
        }
    }
}

fn decimal(text: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    match unsigned.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(unsigned),
    }
}

/// One item of a pack's checklist: its key, kind, label and guidance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub key: &'static str,
    pub kind: &'static str,
    pub label: &'static str,
    pub guidance: &'static str,
}

/// A checklist a pack brings: its key, name, version and items in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checklist {
    pub key: &'static str,
    pub name: &'static str,
    pub version: i64,
    pub items: &'static [Item],
}

/// One answer as a check sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answered<'a> {
    pub checklist: &'a str,
    pub item: &'a str,
    pub kind: &'a str,
    pub answer: Answer<'a>,
    pub note: &'a str,
}

/// What a check says of an answer: fine, kept with a flag, or refused; each with the pack's message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    Fine,
    Flagged(String),
    Refused(String),
}

/// A pack's check, run on every answer.
pub type Check = fn(&Answered<'_>) -> Finding;

/// What a pack adds to inspections: item kinds, checklists and checks.
#[derive(Clone, Default)]
pub struct Inspecting {
    pub kinds: Vec<ItemKind>,
    pub checklists: Vec<Checklist>,
    pub checks: Vec<Check>,
}

impl Inspecting {
    /// The kind with this key: the core's four, then the packs'.
    pub fn kind(&self, key: &str) -> Option<&ItemKind> {
        KINDS.iter().chain(&self.kinds).find(|kind| kind.key == key)
    }

    /// Adds another pack's kinds, checklists and checks after these.
    pub fn add(&mut self, other: Self) {
        self.kinds.extend(other.kinds);
        self.checklists.extend(other.checklists);
        self.checks.extend(other.checks);
    }

    /// The first item kind or checklist key held twice, the core's kinds counted.
    pub fn held_twice(&self) -> Option<&'static str> {
        let kinds = KINDS.iter().chain(&self.kinds).map(|kind| kind.key);
        let mut held = std::collections::HashSet::new();
        kinds
            .chain(self.checklists.iter().map(|checklist| checklist.key))
            .find(|key| !held.insert(*key))
    }

    /// The pack checklist with this key.
    pub fn checklist(&self, key: &str) -> Option<&Checklist> {
        self.checklists.iter().find(|checklist| checklist.key == key)
    }

    /// Runs every check in the order added: the first refusal, else the flags, a line each; empty is fine.
    pub fn check(&self, answered: &Answered) -> Result<String, String> {
        let mut flags = Vec::new();
        for check in &self.checks {
            match check(answered) {
                Finding::Fine => {}
                Finding::Flagged(flag) => flags.push(flag),
                Finding::Refused(why) => return Err(why),
            }
        }
        Ok(flags.join("\n"))
    }
}

/// The fields a print template for `inspections` may name.
pub const INSPECTION_REPORT: &[(&str, Shape)] = &[
    ("number", Shape::Text),
    ("status", Shape::Text),
    ("template", Shape::Text),
    ("template_version", Shape::Text),
    ("site", Shape::Text),
    ("address", Shape::Text),
    ("job", Shape::Text),
    ("inspector", Shape::Text),
    ("started", Shape::Text),
    ("flagged", Shape::Text),
    (
        "items",
        Shape::List(&[
            ("line", Shape::Text),
            ("label", Shape::Text),
            ("guidance", Shape::Text),
            ("kind", Shape::Text),
            ("answer", Shape::Text),
            ("notes", Shape::List(&[("note", Shape::Text)])),
            ("flags", Shape::List(&[("flag", Shape::Text)])),
            (
                "photos",
                Shape::List(&[
                    ("photo", Shape::Image),
                    ("marks", Shape::List(&[("mark", Shape::Text)])),
                    ("key", Shape::List(&[("authors", Shape::Text)])),
                ]),
            ),
        ]),
    ),
    (
        "signed",
        Shape::List(&[("at", Shape::Text), ("signature", Shape::Image)]),
    ),
];
