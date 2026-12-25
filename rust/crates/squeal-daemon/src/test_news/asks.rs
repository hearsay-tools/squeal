//! The questions of one read, each compiled once (032-668).
use rusqlite::{Result, Statement, Transaction};

/// A failure asks up to six questions. Compiling them for each of 40,000 took
/// a quarter of a hook's time. No longer than one read: a connection is shared.
pub(super) struct Asks<'t> {
    tx: &'t Transaction<'t>,
    compiled: Vec<(&'static str, Statement<'t>)>,
}

impl<'t> Asks<'t> {
    pub fn new(tx: &'t Transaction<'t>) -> Self {
        Self {
            tx,
            compiled: vec![],
        }
    }

    pub fn ask(&mut self, sql: &'static str) -> Result<&mut Statement<'t>> {
        let i = match self.compiled.iter().position(|(known, _)| *known == sql) {
            Some(i) => i,
            None => {
                self.compiled.push((sql, self.tx.prepare(sql)?));
                self.compiled.len() - 1
            }
        };
        Ok(&mut self.compiled[i].1)
    }
}
