use super::*;
use squeal_daemon::ledger::{Cursor, Snapshot};
use squeal_engine::revision::{FileStat, Source, Staged};
use std::io;

pub struct File(pub &'static str, pub f64);
impl Source for File {
    fn stat(&mut self, _: &[u8]) -> io::Result<Option<FileStat>> {
        Ok(Some(FileStat {
            mtime_ms: self.1,
            ctime_ms: 2.25,
            size: 120,
            inode: 1 << 40,
        }))
    }
    fn hash(&mut self, _: &[u8]) -> io::Result<Option<String>> {
        Ok(Some(self.0.into()))
    }
    fn now(&mut self) -> i64 {
        12345
    }
}

pub struct Root {
    pub id: String,
    pub cursor: Cursor,
    pub ledger: Ledger,
}
impl Root {
    pub fn new(db: &mut Connection, root: &str) -> Result<Self> {
        let tx = db.transaction()?;
        let id = register(&tx, root, "/repo/.git", root == "/repo", 123)?;
        let snap = load(&tx, &id)?;
        tx.commit()?;
        Ok(Self {
            id,
            cursor: snap.cursor,
            ledger: Ledger::default(),
        })
    }
    pub fn snapshot(&self, db: &mut Connection) -> Result<Snapshot> {
        let tx = db.transaction()?;
        let snap = load(&tx, &self.id)?;
        tx.commit()?;
        Ok(snap)
    }
    pub fn pass(&mut self, db: &mut Connection, stage: Staged) -> Result<()> {
        let pass = Revision::capture(&self.cursor, &self.id, &self.ledger, &stage)?;
        let tx = db.transaction()?;
        let cursor = apply(&tx, &pass)?;
        tx.commit()?;
        self.ledger.accept(stage).unwrap();
        self.cursor = cursor;
        Ok(())
    }
    pub fn exact(&self, names: &[&[u8]]) -> ExactInputs {
        ExactInputs {
            worktree: self.id.clone(),
            revision: self.ledger.number(),
            names: names.iter().map(|n| n.to_vec()).collect(),
        }
    }
    pub fn inventory(&self, names: &[&[u8]]) -> Result<Inventory> {
        Inventory::capture(&self.cursor, &self.ledger, self.exact(names))
    }
    pub fn publish(&mut self, db: &mut Connection, names: &[&[u8]]) -> Result<()> {
        let inv = self.inventory(names)?;
        let tx = db.transaction()?;
        let cursor = replace_exact(&tx, &inv)?;
        tx.commit()?;
        self.cursor = cursor;
        Ok(())
    }
}
