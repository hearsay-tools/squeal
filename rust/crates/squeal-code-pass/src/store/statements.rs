//! rusqlite's optional connection cache isn't enabled. Scope prepared statements
//! to one borrowed job instead: a fixed set of SQL literals, dropped before commit.
use super::Scratch;
use rusqlite::{Connection, Params, Result, Row, Statement};
use std::{cell::RefCell, collections::HashMap, ops::Deref};

pub struct Borrowed<'a> {
    db: &'a Connection,
    statements: RefCell<HashMap<&'static str, Statement<'a>>>,
}
impl<'a> Borrowed<'a> {
    pub(super) fn new(db: &'a Connection) -> Self {
        Self {
            db,
            statements: RefCell::default(),
        }
    }
}
impl Deref for Borrowed<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.db
    }
}

pub trait Database: Deref<Target = Connection> {
    fn statement<T>(
        &self,
        sql: &'static str,
        run: impl FnOnce(&mut Statement) -> Result<T>,
    ) -> Result<T> {
        run(&mut self.prepare(sql)?)
    }
    fn execute_cached(&self, sql: &'static str, params: impl Params) -> Result<usize> {
        self.statement(sql, |stmt| stmt.execute(params))
    }
    fn query_cached<T>(
        &self,
        sql: &'static str,
        params: impl Params,
        read: impl FnOnce(&Row) -> Result<T>,
    ) -> Result<T> {
        self.statement(sql, |stmt| stmt.query_row(params, read))
    }
}
impl Database for Scratch {}
impl Database for Borrowed<'_> {
    fn statement<T>(
        &self,
        sql: &'static str,
        run: impl FnOnce(&mut Statement) -> Result<T>,
    ) -> Result<T> {
        use std::collections::hash_map::Entry;
        let mut statements = self.statements.borrow_mut();
        let stmt = match statements.entry(sql) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(self.db.prepare(sql)?),
        };
        run(stmt)
    }
}
