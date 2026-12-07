use crate::{Approval, Fail, Files, Id, Inspecting, Needs, Print, Record, Right, Tx, Version, Who, Word};

/// The body of a list read: the records of one page.
pub type Lister = fn(&Who, &mut dyn Tx, &str) -> Result<Vec<Record>, Fail>;

/// What a store handler is called with: the caller, the body, the change's time, a fresh id each time it asks, the host's files, the packs' approval kinds, every declared right, the operation's name, where it hands the versions it keeps, what the packs add to inspections and their prints.
pub struct Call<'a> {
    pub who: &'a Who,
    pub body: &'a str,
    pub at: i64,
    pub fresh: &'a dyn Fn() -> Id,
    pub files: &'a dyn Files,
    pub approvals: &'a [Approval],
    pub rights: &'a [Right],
    pub operation: &'a str,
    pub kept: &'a dyn Fn(Version),
    pub inspecting: &'a Inspecting,
    pub prints: &'a [Print],
}

/// What an operation does to the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Read,
    Write,
    Create,
    Closed,
}

/// The body of an operation, by what it may touch.
#[derive(Clone, Copy)]
pub enum Handler {
    Store(fn(&Call, &mut dyn Tx) -> Result<String, Fail>),
    List(&'static str, Lister),
    Closed(fn(&Who, &str) -> Result<String, Fail>),
}

/// An operation's declaration: its name, kind, the word or right it needs, its queries and its body.
#[derive(Clone, Copy)]
pub struct Declaration {
    name: &'static str,
    kind: Kind,
    needs: Needs,
    queries: &'static [&'static str],
    handler: Handler,
    by_hand: bool,
}

/// What an assistant is offered of an operation: a read tool, a proposal a person confirms, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Offer {
    Read,
    Proposal,
    ByHand,
}

impl Declaration {
    /// A read: runs its queries in a transaction and leaves nothing behind.
    pub const fn read(
        name: &'static str,
        needs: Needs,
        queries: &'static [&'static str],
        handler: fn(&Call, &mut dyn Tx) -> Result<String, Fail>,
    ) -> Self {
        Self {
            name,
            kind: Kind::Read,
            needs,
            queries,
            handler: Handler::Store(handler),
            by_hand: false,
        }
    }

    /// A list read: returns records of one kind, each with every extension on that kind under `ext`.
    pub const fn list(
        name: &'static str,
        needs: Needs,
        record: &'static str,
        queries: &'static [&'static str],
        handler: Lister,
    ) -> Self {
        Self {
            name,
            kind: Kind::Read,
            needs,
            queries,
            handler: Handler::List(record, handler),
            by_hand: false,
        }
    }

    /// A write: runs its queries in a transaction that also leaves one audit row and one event.
    pub const fn write(
        name: &'static str,
        needs: Needs,
        queries: &'static [&'static str],
        handler: fn(&Call, &mut dyn Tx) -> Result<String, Fail>,
    ) -> Self {
        Self {
            name,
            kind: Kind::Write,
            needs,
            queries,
            handler: Handler::Store(handler),
            by_hand: false,
        }
    }

    /// A create: a write that runs once per `Idempotency-Key` and answers a repeat with its first answer.
    pub const fn create(
        name: &'static str,
        needs: Needs,
        queries: &'static [&'static str],
        handler: fn(&Call, &mut dyn Tx) -> Result<String, Fail>,
    ) -> Self {
        Self {
            name,
            kind: Kind::Create,
            needs,
            queries,
            handler: Handler::Store(handler),
            by_hand: false,
        }
    }

    /// A closed operation: answers from who and the input alone, with no store.
    pub const fn closed(name: &'static str, needs: Needs, handler: fn(&Who, &str) -> Result<String, Fail>) -> Self {
        Self {
            name,
            kind: Kind::Closed,
            needs,
            queries: &[],
            handler: Handler::Closed(handler),
            by_hand: false,
        }
    }

    /// The operation's name, its path under a mount's prefix.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// What the operation does to the store.
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// The word or right a caller must hold.
    pub const fn needs(&self) -> Needs {
        self.needs
    }

    /// The only queries the operation may run.
    pub const fn queries(&self) -> &'static [&'static str] {
        self.queries
    }

    /// The operation's body.
    pub const fn handler(&self) -> Handler {
        self.handler
    }

    /// The same operation, never offered to an assistant: a delete, a file or a contact.
    #[must_use]
    pub const fn by_hand(self) -> Self {
        Self { by_hand: true, ..self }
    }

    /// What an assistant is offered: members and settings are only ever by hand, a write only as a proposal.
    pub const fn offer(&self) -> Offer {
        match (self.by_hand, self.kind, self.needs) {
            (true, _, _) | (_, _, Needs::Word(Word::Members | Word::Settings)) => Offer::ByHand,
            (false, Kind::Read | Kind::Closed, _) => Offer::Read,
            (false, Kind::Write | Kind::Create, _) => Offer::Proposal,
        }
    }
}

#[macro_export]
macro_rules! read {
    ($name:literal, needs: $word:ident, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::read($name, $crate::Needs::Word($crate::Word::$word), &[$($query),*], $handler)
    };
    ($name:literal, right: $right:expr, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::read($name, $crate::Needs::Right($right), &[$($query),*], $handler)
    };
}

#[macro_export]
macro_rules! list {
    ($name:literal, needs: $word:ident, record: $record:literal, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::list($name, $crate::Needs::Word($crate::Word::$word), $record, &[$($query),*], $handler)
    };
    ($name:literal, right: $right:expr, record: $record:literal, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::list($name, $crate::Needs::Right($right), $record, &[$($query),*], $handler)
    };
}

#[macro_export]
macro_rules! write {
    ($name:literal, needs: $word:ident, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::write($name, $crate::Needs::Word($crate::Word::$word), &[$($query),*], $handler)
    };
    ($name:literal, right: $right:expr, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::write($name, $crate::Needs::Right($right), &[$($query),*], $handler)
    };
}

#[macro_export]
macro_rules! create {
    ($name:literal, needs: $word:ident, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::create($name, $crate::Needs::Word($crate::Word::$word), &[$($query),*], $handler)
    };
    ($name:literal, right: $right:expr, queries: [$($query:expr),* $(,)?], $handler:expr $(,)?) => {
        $crate::Declaration::create($name, $crate::Needs::Right($right), &[$($query),*], $handler)
    };
}

#[macro_export]
macro_rules! closed {
    ($name:literal, needs: $word:ident, $handler:expr $(,)?) => {
        $crate::Declaration::closed($name, $crate::Needs::Word($crate::Word::$word), $handler)
    };
    ($name:literal, right: $right:expr, $handler:expr $(,)?) => {
        $crate::Declaration::closed($name, $crate::Needs::Right($right), $handler)
    };
}
