//! The first graph at a digest wins. Only bind the list to that graph if
//! the captured environment and raw walk bytes actually agree.
use super::{Packed, TestFileRef, mirror::Walk};
use miniz_oxide::inflate::{
    TINFLStatus,
    core::{DecompressorOxide, decompress, inflate_flags},
    decompress_to_vec,
};
use rusqlite::{Result, Statement, Transaction, params};
use squeal_keys::digest::sha256;
#[cfg(test)]
use std::cell::Cell;
use std::{cell::RefCell, collections::HashMap};

/// Stable zlib and older Rust releases can encode the same walk differently.
/// On a mismatch bound the store read by the graph we just packed. A prefix,
/// sync flush or trailing bytes never prove equality, even if a reader accepts them.
///
/// Each graph is unpacked against the same stored bytes once (032-1307). The answer
/// follows from these bytes alone, so no write and no other process can end it.
fn same_walk(stored: &[u8], packed: &Packed) -> bool {
    if stored == packed.bytes {
        return true;
    }
    #[cfg(test)]
    if !REMEMBERS.get() {
        return unpacked_same(stored, packed);
    }
    let pair = sha256(&[packed.hash.as_bytes(), stored]);
    COMPARED.with_borrow_mut(|compared| {
        if let Some(&same) = compared.get(&pair) {
            return same;
        }
        if compared.len() == PAIRS {
            compared.clear();
        }
        let same = unpacked_same(stored, packed);
        compared.insert(pair, same);
        same
    })
}

/// 32,768 slots of 34 bytes: about 1.1 MB when full, for all worktrees of the daemon.
const PAIRS: usize = 28_000;

thread_local! {
    /// By the hash of the new graph and the stored bytes: whether they are one graph.
    static COMPARED: RefCell<HashMap<[u8; 32], bool>> = RefCell::default();
}

fn unpacked_same(stored: &[u8], packed: &Packed) -> bool {
    #[cfg(test)]
    UNPACKED.set(UNPACKED.get() + 1);
    let Ok(raw) = decompress_to_vec(&packed.bytes) else {
        return false;
    };
    let mut prior = vec![0; raw.len() + 1];
    let (status, read, written) = decompress(
        &mut DecompressorOxide::new(),
        stored,
        &mut prior,
        0,
        inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
    );
    status == TINFLStatus::Done && read == stored.len() && prior[..written] == raw
}

#[cfg(test)]
thread_local! {
    /// Stored walks that this thread looked up.
    pub(super) static READ: Cell<usize> = const { Cell::new(0) };
    /// Walks that this thread unpacked to compare them.
    pub(super) static UNPACKED: Cell<usize> = const { Cell::new(0) };
    /// Off: as before 032-1307, for the comparison of both.
    pub(super) static REMEMBERS: Cell<bool> = const { Cell::new(true) };
}
#[cfg(test)]
pub(super) fn forget() {
    COMPARED.take();
}

pub(super) struct Writer<'a> {
    prior: Statement<'a>,
    insert: Statement<'a>,
    bind: Statement<'a>,
    bound: Statement<'a>,
    unbind: Statement<'a>,
    fresh: bool,
}

impl<'a> Writer<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            // Every file occurs once in this inventory. If there are no
            // imports yet, no file in this batch needs a lookup.
            fresh: !tx.prepare("SELECT 1 FROM test_file_imports")?.exists([])?,
            prior: tx.prepare(
                "SELECT environment,imports FROM test_file_imports WHERE project=? AND path=? AND key=?",
            )?,
            insert: tx.prepare(
                "INSERT INTO test_file_imports(project,path,key,environment,imports,recorded_at)
                 VALUES (?,?,?,?,?,?)",
            )?,
            bind: tx.prepare(
                "INSERT INTO test_file_list_walks
                 (project,path,key,walk_hash,list_updated_at,list_updated_by,recorded_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?5) ON CONFLICT(project,path) DO UPDATE SET
                 key=excluded.key,walk_hash=excluded.walk_hash,list_updated_at=excluded.list_updated_at,
                 list_updated_by=excluded.list_updated_by,recorded_at=excluded.recorded_at
                 WHERE list_updated_at<>excluded.list_updated_at OR list_updated_by<>excluded.list_updated_by
                    OR key<>excluded.key OR walk_hash<>excluded.walk_hash OR recorded_at<>excluded.recorded_at",
            )?,
            bound: tx.prepare("SELECT 1 FROM test_file_list_walks WHERE project=? AND path=?")?,
            unbind: tx.prepare("DELETE FROM test_file_list_walks WHERE project=? AND path=?")?,
        })
    }

    /// Bind the list that `by` just wrote to this stored walk, or to none.
    pub fn bind(
        &mut self,
        (by, at): (&str, i64),
        file: &TestFileRef,
        walk: Option<&Walk>,
    ) -> Result<()> {
        let id = [&file.project, &file.path];
        if let Some(walk) = walk {
            self.bind.execute(params![
                file.project,
                file.path,
                walk.key,
                walk.hash,
                at,
                by
            ])?;
        } else if self.bound.exists(id)? {
            self.unbind.execute(id)?;
        }
        Ok(())
    }

    /// Whether the store has exactly this walk at this key now.
    pub fn store(
        &mut self,
        (env, at): (&str, i64),
        file: &TestFileRef,
        key: &str,
        walk: &Packed,
    ) -> Result<bool> {
        let mut matches = None;
        if !self.fresh {
            #[cfg(test)]
            READ.set(READ.get() + 1);
            let mut rows = self.prior.query([&file.project, &file.path, key])?;
            if let Some(r) = rows.next()? {
                matches = Some(
                    r.get_ref(0)?.as_str()? == env && same_walk(r.get_ref(1)?.as_blob()?, walk),
                );
            }
        }
        if matches.is_none() {
            self.insert
                .execute(params![file.project, file.path, key, env, walk.bytes, at])?;
        }
        Ok(matches.unwrap_or(true))
    }
}
