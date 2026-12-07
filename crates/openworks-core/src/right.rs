use std::collections::BTreeSet;

use crate::{Id, Role, Word};

/// A named right: one of the core's five, or one a pack declares under its own key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Right {
    Plan,
    Approve,
    Equipment,
    Documents,
    Manpower,
    Pack(&'static str),
}

impl Right {
    /// The core's rights, declared whatever packs are installed.
    pub const CORE: [Self; 5] = [
        Self::Plan,
        Self::Approve,
        Self::Equipment,
        Self::Documents,
        Self::Manpower,
    ];

    /// The right as it is stored and read.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Plan => "plan",
            Self::Approve => "approve",
            Self::Equipment => "equipment",
            Self::Documents => "documents",
            Self::Manpower => "manpower",
            Self::Pack(key) => key,
        }
    }

    /// Whether a Member's hold reaches only their projects: every right but Equipment and Documents, whose bookings and papers are the company's.
    pub const fn scoped(self) -> bool {
        !matches!(self, Self::Equipment | Self::Documents)
    }
}

/// What an operation needs of its caller: a word of their role, or a right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Needs {
    Word(Word),
    Right(Right),
}

impl Needs {
    /// The word's or the right's name as a caller sees it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Word(word) => word.name(),
            Self::Right(right) => right.key(),
        }
    }
}

impl From<Word> for Needs {
    fn from(word: Word) -> Self {
        Self::Word(word)
    }
}

impl From<Right> for Needs {
    fn from(right: Right) -> Self {
        Self::Right(right)
    }
}

/// The rights a person holds. Only `resolve` builds one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rights(Vec<Right>);

impl Rights {
    /// Of the declared rights, those the role holds or the given keys name, less what `keeps` drops; none for a Viewer.
    pub fn resolve(role: Role, declared: &[Right], given: &[String], keeps: &dyn Fn(Right) -> bool) -> Self {
        if role == Role::Viewer {
            return Self::default();
        }
        Self(
            declared
                .iter()
                .copied()
                .filter(|right| role.holds(*right) || given.iter().any(|key| key == right.key()))
                .filter(|right| keeps(*right))
                .collect(),
        )
    }

    /// Whether the right is held.
    pub fn holds(&self, right: Right) -> bool {
        self.0.contains(&right)
    }

    /// Every held right, in declared order.
    pub fn iter(&self) -> impl Iterator<Item = Right> + '_ {
        self.0.iter().copied()
    }
}

/// Whether a worker save changes the rights someone holds: the user tied to it and its team's rights, before and after.
pub fn regrants(before: (Option<&Id>, &[String]), after: (Option<&Id>, &[String])) -> bool {
    held(before) != held(after)
}

fn held<'a>((person, rights): (Option<&'a Id>, &'a [String])) -> Option<(&'a Id, BTreeSet<&'a str>)> {
    let rights: BTreeSet<&str> = rights.iter().map(String::as_str).collect();
    person.filter(|_| !rights.is_empty()).map(|person| (person, rights))
}
