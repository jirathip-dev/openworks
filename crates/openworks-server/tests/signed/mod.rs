use openworks::{Caller, Files, Host, Via};
use openworks_core::{Fail, Id, Tx};
use openworks_server::Store;

/// A host over a store whose credential is an email, signing in to one org as `person:<email>`.
pub struct Signed<'a> {
    pub store: &'a Store,
    pub org: Id,
}

impl Host for &Signed<'_> {
    fn who(&self, credential: &str) -> Option<Caller> {
        Some(Caller {
            person: Id(format!("person:{credential}")),
            email: credential.to_owned(),
            org: self.org.clone(),
            via: Via::Person,
        })
    }

    fn transact(&self, work: &mut dyn FnMut(&mut dyn Tx) -> Result<(), Fail>) -> Result<(), Fail> {
        (&self.store).transact(work)
    }

    fn id(&self) -> Id {
        (&self.store).id()
    }

    fn now(&self) -> i64 {
        (&self.store).now()
    }

    fn files(&self) -> &dyn Files {
        (&self.store).files()
    }

    fn name(&self, key: &str) -> Option<String> {
        (&self.store).name(key)
    }
}
