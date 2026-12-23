//! 032-427: a native registration whose worktree Git no longer lists. Its
//! store row names the former root, and the worktree ID (a hash of that
//! exact path) proves the row. The path is a label for the confirmation
//! only: it grants no access, and retirement stays the whole clone's fenced
//! Shutdown.
//!
//! What the reads open: an `immutable` read opens the database file alone,
//! never a sidecar, and takes no lock. Only when it misses beside a live WAL
//! (a `-wal` with frames and a `-shm`) does a plain read-only connection
//! open the existing `-wal` and `-shm`. That one cannot prevent SQLite from
//! recreating them if the last writer closes, and removes both, between the
//! check and the open; it only detects a changed identity afterwards and
//! refuses. A `-wal` with frames and no `-shm` is never opened.
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use squeal_store::layout;
use std::{
    io,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Why no safe read names a removed worktree. `former` is a hash-proven
/// path a refused read did see, the only one a recovery may name.
#[derive(Debug)]
pub(super) struct Unnamed {
    pub why: String,
    pub former: Option<PathBuf>,
}
impl From<String> for Unnamed {
    fn from(why: String) -> Self {
        Self { why, former: None }
    }
}
impl From<&str> for Unnamed {
    fn from(why: &str) -> Self {
        why.to_owned().into()
    }
}

/// The former root of worktree `id` in the clone at `common`, or why no
/// safe read names it.
pub(super) fn former_root(common: &Path, id: &str) -> Result<PathBuf, Unnamed> {
    let dir = common.join("squeal");
    let meta = dir.symlink_metadata().map_err(|e| format!("store: {e}"))?;
    if !meta.is_dir() || meta.uid() != squeal_presence::host::uid() {
        return Err("unsafe store directory".into());
    }
    let store = dir.join("store.sqlite");
    let before = files(&store)?;
    if before[0].is_none() {
        return Err("no store".into());
    }
    if before[3].is_some_and(|f| f.len > 0) {
        return Err("store has a rollback journal".into());
    }
    let live = matches!((before[1], before[2]), (Some(wal), Some(_)) if wal.len > 0);
    let proven = |root: Option<String>| -> Result<PathBuf, Unnamed> {
        let root = root.ok_or("no store record")?;
        let path = PathBuf::from(&root);
        if !safe(&path) || layout::worktree_id_of_real_path(&root) != id {
            return Err("store record does not match the worktree".into());
        }
        Ok(path)
    };
    // A fresh store can hold even its schema only in the WAL: an immutable
    // miss or failure there is no answer, so read beside the live WAL.
    match read(&store, true, id) {
        // A row read during a checkpoint is still proven by its hash.
        Ok(Some(root)) => proven(Some(root)),
        Err(_) | Ok(None) if live => {
            let path = proven(read(&store, false, id)?)?;
            // The writer may append or checkpoint meanwhile; only a
            // replaced or vanished file can be one SQLite recreated.
            let after = files(&store)?;
            if (0..3).any(|i| before[i].map(File::id) != after[i].map(File::id)) {
                return Err(Unnamed {
                    why: "store files changed during the read".into(),
                    former: Some(path),
                });
            }
            Ok(path)
        }
        Err(why) => Err(why.into()),
        Ok(None) if before[1].is_some_and(|wal| wal.len > 0) => {
            Err("store WAL has no shared memory file".into())
        }
        // A miss proves nothing unless the file stayed put.
        Ok(None) if files(&store)?[0] != before[0] => Err("store changed during the read".into()),
        Ok(None) => Err("no store record".into()),
    }
}

/// Absolute, canonical in form and printable on one line. Checked on the
/// raw bytes: `Path::components` silently drops `.` and doubled slashes.
fn safe(path: &Path) -> bool {
    let bytes = path.as_os_str().as_bytes();
    bytes.first() == Some(&b'/')
        && bytes.len() > 1
        && !bytes.iter().any(|b| b.is_ascii_control())
        && bytes[1..]
            .split(|b| *b == b'/')
            .all(|part| !matches!(part, b"" | b"." | b".."))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct File {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}
impl File {
    fn id(self) -> (u64, u64) {
        (self.dev, self.ino)
    }
}
// The store and its sidecars, each a private regular file with one link.
fn files(store: &Path) -> Result<[Option<File>; 4], String> {
    let mut out = [None; 4];
    for (i, suffix) in std::iter::once("").chain(SIDECARS).enumerate() {
        let mut name = store.as_os_str().to_owned();
        name.push(suffix);
        let path = PathBuf::from(name);
        match path.symlink_metadata() {
            Ok(m) if m.is_file() && m.nlink() == 1 && m.uid() == squeal_presence::host::uid() => {
                out[i] = Some(File {
                    dev: m.dev(),
                    ino: m.ino(),
                    len: m.len(),
                    mtime: (m.mtime(), m.mtime_nsec()),
                    ctime: (m.ctime(), m.ctime_nsec()),
                });
            }
            Ok(_) => return Err(format!("unsafe store file {}", path.display())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(out)
}

fn read(store: &Path, immutable: bool, id: &str) -> Result<Option<String>, String> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let conn = if immutable {
        Connection::open_with_flags(uri(store), flags | OpenFlags::SQLITE_OPEN_URI)
    } else {
        Connection::open_with_flags(store, flags)
    };
    let sqlite = |e: rusqlite::Error| format!("store unreadable: {e}");
    let conn = conn.map_err(sqlite)?;
    conn.busy_timeout(std::time::Duration::from_secs(1))
        .map_err(sqlite)?;
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(sqlite)?;
    if version != 1 {
        return if immutable {
            Ok(None)
        } else {
            Err(format!("store schema {version}"))
        };
    }
    let root = conn
        .query_row("SELECT root FROM worktrees WHERE id = ?1", [id], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .map_err(sqlite)?;
    conn.close().map_err(|(_, e)| sqlite(e))?;
    Ok(root)
}

// Every byte but the unreserved ones and `/` percent-encoded.
fn uri(path: &Path) -> String {
    let mut uri = String::from("file:");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri + "?immutable=1"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // Production passes a real common directory. On macOS even the temp
    // parent can be a symlink, which SQLite rejects with NOFOLLOW.
    fn fixture_root() -> tempfile::TempDir {
        tempfile::tempdir_in(std::env::temp_dir().canonicalize().unwrap()).unwrap()
    }

    fn store(dir: &Path, rows: &[(&str, &str)], wal: bool) -> Connection {
        fs::create_dir_all(dir.join("squeal")).unwrap();
        let db = Connection::open(dir.join("squeal/store.sqlite")).unwrap();
        let mode = if wal { "WAL" } else { "DELETE" };
        db.execute_batch(&format!(
            "PRAGMA journal_mode={mode}; PRAGMA user_version=1; CREATE TABLE worktrees(id TEXT PRIMARY KEY, root TEXT NOT NULL);"
        ))
        .unwrap();
        for (id, root) in rows {
            db.execute("INSERT INTO worktrees VALUES (?1, ?2)", [id, root])
                .unwrap();
        }
        db
    }
    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(dir.join("squeal"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn a_hash_proven_row_names_the_former_root_without_creating_files() {
        let tmp = fixture_root();
        let common = tmp.path().join(".git");
        let gone = "/gone/linked tree";
        let id = layout::worktree_id_of_real_path(gone);
        drop(store(&common, &[(&id, gone)], false));
        let before = names(&common);
        assert_eq!(former_root(&common, &id).unwrap(), Path::new(gone));
        assert_eq!(names(&common), before);
        // A row naming a path that does not hash to the ID is not proof.
        let other = layout::worktree_id_of_real_path("/elsewhere");
        drop(store(&tmp.path().join("b"), &[(&other, gone)], false));
        assert!(former_root(&tmp.path().join("b"), &other).is_err());
        assert!(former_root(&common, &"0".repeat(16)).is_err());
    }

    #[test]
    fn unsafe_paths_and_files_are_refused() {
        for bad in [
            "relative/x",
            "/a/../b",
            "/a/./b",
            "/a/.",
            "/a//b",
            "/a/\nb",
            "/a/",
            "/",
        ] {
            assert!(!safe(Path::new(bad)), "{bad}");
        }
        let tmp = fixture_root();
        let real = tmp.path().join("real");
        drop(store(&real, &[], false));
        let linked = tmp.path().join("linked/.git");
        fs::create_dir_all(linked.join("squeal")).unwrap();
        std::os::unix::fs::symlink(
            real.join("squeal/store.sqlite"),
            linked.join("squeal/store.sqlite"),
        )
        .unwrap();
        let err = former_root(&linked, &"0".repeat(16)).unwrap_err();
        assert!(err.why.contains("unsafe store file"), "{err:?}");
    }

    #[test]
    fn a_live_wal_row_is_read_beside_its_sidecars() {
        let tmp = fixture_root();
        let common = tmp.path().join(".git");
        let gone = "/gone/wal";
        let id = layout::worktree_id_of_real_path(gone);
        let writer = store(&common, &[], true);
        writer
            .execute_batch("PRAGMA wal_autocheckpoint=0; PRAGMA wal_checkpoint(TRUNCATE);")
            .unwrap();
        writer
            .execute("INSERT INTO worktrees VALUES (?1, ?2)", [&id, gone])
            .unwrap();
        let before = names(&common);
        assert_eq!(former_root(&common, &id).unwrap(), Path::new(gone));
        assert_eq!(names(&common), before);
        // The writer appending meanwhile is no reason to refuse.
        writer
            .execute("INSERT INTO worktrees VALUES ('x', '/x')", [])
            .unwrap();
        assert_eq!(former_root(&common, &id).unwrap(), Path::new(gone));
        drop(writer);
    }

    // A crash leaves a WAL with frames and no -shm. A closed WAL store has
    // neither. No read may create either sidecar.
    #[test]
    fn a_bare_wal_or_closed_store_gets_no_sidecars() {
        let tmp = fixture_root();
        let gone = "/gone/crashed";
        let id = layout::worktree_id_of_real_path(gone);
        let writer = store(&tmp.path().join("live"), &[], true);
        writer
            .execute_batch("PRAGMA wal_autocheckpoint=0; PRAGMA wal_checkpoint(TRUNCATE);")
            .unwrap();
        writer
            .execute("INSERT INTO worktrees VALUES (?1, ?2)", [&id, gone])
            .unwrap();
        let crashed = tmp.path().join("crashed/.git");
        fs::create_dir_all(crashed.join("squeal")).unwrap();
        for name in ["store.sqlite", "store.sqlite-wal"] {
            fs::copy(
                tmp.path().join("live/squeal").join(name),
                crashed.join("squeal").join(name),
            )
            .unwrap();
        }
        let wal = fs::read(crashed.join("squeal/store.sqlite-wal")).unwrap();
        assert!(!wal.is_empty());
        let err = former_root(&crashed, &id).unwrap_err();
        assert!(err.why.contains("no shared memory"), "{err:?}");
        assert!(err.former.is_none());
        assert_eq!(names(&crashed), ["store.sqlite", "store.sqlite-wal"]);
        assert_eq!(
            fs::read(crashed.join("squeal/store.sqlite-wal")).unwrap(),
            wal
        );
        drop(writer);
        // The last close checkpointed and removed both sidecars.
        let closed = tmp.path().join("live");
        assert_eq!(names(&closed), ["store.sqlite"]);
        assert_eq!(former_root(&closed, &id).unwrap(), Path::new(gone));
        assert_eq!(names(&closed), ["store.sqlite"]);
    }
}
