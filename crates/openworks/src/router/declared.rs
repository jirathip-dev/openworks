use openworks_core::{Fail, Row, Tx, Value};

use super::json;

pub(super) struct Declared<'a> {
    tx: &'a mut dyn Tx,
    queries: &'static [&'static str],
    pub(super) stored: Option<String>,
}

impl<'a> Declared<'a> {
    pub(super) fn new(tx: &'a mut dyn Tx, queries: &'static [&'static str]) -> Self {
        Self {
            tx,
            queries,
            stored: None,
        }
    }
}

impl Tx for Declared<'_> {
    fn run(&mut self, sql: &'static str, params: &[Value]) -> Result<Vec<Row>, Fail> {
        if !self.queries.contains(&sql) {
            return Err(Fail::Undeclared(sql));
        }
        let rows = self.tx.run(sql, params)?;
        if sql == openworks_db::attachments::ADD {
            self.stored = Some(json::stored_file(params));
        }
        Ok(rows)
    }
}
