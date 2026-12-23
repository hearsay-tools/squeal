//! One read connection of a journal, for the question it asks at each step:
//! did shared inputs grow? A snapshot opens the store and hashes its schema,
//! about 0.1 ms with a warm cache and more beside load (032-554).
//!
//! It never says that anything moved, only that nothing did. Everything else
//! goes to a validated snapshot: another stamp, another schema, any error.
//! It is the one read handle outside `writer/database.rs`, and it is kept only
//! after a snapshot from there validated the same store.
use crate::{inventory, scratch::Scratch};
use rusqlite::{Connection, OpenFlags, Result, Transaction};
use squeal_store::StoreKind;
use std::io;

#[cfg(test)]
thread_local! {
    pub(super) static SNAPSHOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Default)]
pub(super) struct Reader(Option<Open>);

struct Open {
    scratch: Scratch,
    db: Connection,
    /// Of the schema that a snapshot validated.
    schema: i64,
    /// `data_version` at the last look, and the stamp seen there.
    last: Option<(i64, u64)>,
}

/// It is in the file, so it has the same value on every connection.
pub(super) fn schema(tx: &Transaction<'_>) -> Result<i64> {
    tx.query_row("PRAGMA main.schema_version", [], |r| r.get(0))
}

impl Reader {
    /// After a snapshot that validated the store at this schema version.
    pub fn validated(&mut self, scratch: &Scratch, schema: i64) {
        if self.0.as_ref().is_some_and(|open| open.schema == schema) {
            return;
        }
        self.0 = connect(scratch)
            .inspect_err(|e| eprintln!("reader of shared inputs: {e}"))
            .ok()
            .map(|db| Open {
                scratch: scratch.clone(),
                db,
                schema,
                last: None,
            });
    }

    /// Whether the store still has this growth stamp now, for certain.
    pub fn still(&mut self, stamp: u64) -> bool {
        let Some(open) = &mut self.0 else {
            return false;
        };
        // Like each snapshot: the path must still name the file that was opened.
        let same = open.scratch.database(StoreKind::Main).is_ok();
        match open.stamp() {
            Ok(Some(now)) if same => now == stamp,
            _ => {
                self.0 = None;
                false
            }
        }
    }
}

impl Open {
    /// `None` at another schema.
    fn stamp(&mut self) -> Result<Option<u64>> {
        // Moves with each commit of any other connection, the writer's too.
        let version =
            |db: &Connection| db.query_row("PRAGMA main.data_version", [], |r| r.get::<_, i64>(0));
        let now = version(&self.db)?;
        if let Some((then, stamp)) = self.last
            && then == now
        {
            return Ok(Some(stamp));
        }
        let tx = self.db.transaction()?;
        if schema(&tx)? != self.schema {
            return Ok(None);
        }
        let stamp = inventory::stamp(&tx)?;
        // Of this snapshot, not of the look before it.
        let now = version(&tx)?;
        tx.commit()?;
        self.last = Some((now, stamp));
        Ok(Some(stamp))
    }
}

fn connect(scratch: &Scratch) -> io::Result<Connection> {
    let path = scratch.database(StoreKind::Main)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NOFOLLOW
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(path, flags).map_err(io::Error::other)?;
    // It reads one row of `meta`: 64 KiB of pages are plenty.
    db.execute_batch("PRAGMA cache_size=-64")
        .map_err(io::Error::other)?;
    db.busy_timeout(std::time::Duration::ZERO)
        .map_err(io::Error::other)?;
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal::{main_snapshot, queue::Request},
        writer::{Job, Priority, Writers},
    };
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn a_step_opens_the_store_only_after_growth_and_a_forced_refresh_always() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let writer = writers.writer(StoreKind::Main);
        let temp = tempfile::tempdir().unwrap();
        let env = squeal_worktree::WorktreeEnv::new(
            root,
            temp.path().into(),
            temp.path().into(),
            "/usr/bin/git".into(),
            Some("/usr/bin/true".into()),
            Default::default(),
        )
        .unwrap();
        let reg = squeal_engine::assembly::Registration::new(env, "/unused".into(), "alpha".into());
        let mut journal = crate::journal::Journal::start(&scratch, &writer, reg, 0, 100).unwrap();
        let commit = |sql: &'static str| {
            let job = Job::new("a", Priority::Ledger, move |tx| tx.execute(sql, []));
            Request::new(job).wait(&writer).unwrap();
        };
        assert!(!journal.sync_shared().unwrap());
        SNAPSHOTS.set(0);
        // Each commit moves the writer's count, so each step has to look.
        for _ in 0..20 {
            commit("INSERT OR REPLACE INTO meta VALUES ('other',random())");
            assert!(!journal.sync_shared().unwrap());
        }
        assert_eq!(SNAPSHOTS.take(), 0);
        assert!(!journal.refresh_shared().unwrap());
        assert_eq!(SNAPSHOTS.take(), 1);
        commit("INSERT OR REPLACE INTO meta VALUES ('dev.inventory.growth','1')");
        journal.sync_shared().unwrap();
        assert_eq!(SNAPSHOTS.take(), 1);
        journal.sync_shared().unwrap();
        assert_eq!(SNAPSHOTS.take(), 0);
        journal.retire().unwrap();
        writers.close().unwrap();
    }

    #[test]
    fn only_growth_or_another_schema_needs_a_snapshot() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let writer = writers.writer(StoreKind::Main);
        let set = |key: &'static str, value: &'static str| {
            let job = Job::new("a", Priority::Ledger, move |tx| {
                tx.execute("INSERT OR REPLACE INTO meta VALUES (?,?)", [key, value])
            });
            Request::new(job).wait(&writer).unwrap();
        };
        let mut reader = Reader::default();
        assert!(!reader.still(0), "nothing is validated yet");
        let version = main_snapshot(&scratch, schema).unwrap();
        reader.validated(&scratch, version);
        assert!(reader.still(0));
        for value in ["1", "2", "3"] {
            set("other", value);
            assert!(reader.still(0), "a commit without growth");
        }
        set("dev.inventory.growth", "1");
        assert!(!reader.still(0));
        assert!(reader.still(1), "the same connection answers after it");
        // An open reader does not keep the writer from emptying its log.
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        crate::poll::until(end, 20, || writer.stats().shrinks > 0);
        assert!(reader.still(1));
        // Another file at the same path: the open handle still reads the old one.
        let path = scratch.database(StoreKind::Main).unwrap();
        let aside = root.join("aside");
        fs::rename(&path, &aside).unwrap();
        fs::copy(&aside, &path).unwrap();
        assert!(!reader.still(1), "this is not the store it opened");
        fs::rename(&aside, &path).unwrap();
        let version = main_snapshot(&scratch, schema).unwrap();
        reader.validated(&scratch, version);
        assert!(reader.still(1));
        let other = Connection::open(path).unwrap();
        other.execute_batch("CREATE TABLE foreign_one(a)").unwrap();
        assert!(!reader.still(1), "this schema is not validated");
        assert!(reader.0.is_none());
        drop(other);
        let _ = writers.close();
    }
}
