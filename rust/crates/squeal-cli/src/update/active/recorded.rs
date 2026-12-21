//! 032-427: a native registration whose worktree Git no longer lists. Its
//! store row names the former root, and the worktree ID (a hash of that
//! exact path) proves the row. The path is a label for the confirmation
//! only: it grants no access, and retirement stays the whole clone's fenced
//! Shutdown. Reads create no file: `immutable` first, then, only beside a
//! live WAL, a plain read-only connection whose sidecars must not change.
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use squeal_store::layout;
use std::{
    io,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

type Why = String;
const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

/// The former root of worktree `id` in the clone at `common`, or why no
/// safe read names it.
pub(super) fn former_root(common: &Path, id: &str) -> Result<PathBuf, Why> {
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
    // A fresh store can hold even its schema only in the WAL: an immutable
    // miss or failure there is no answer, so read beside the live WAL.
    let found = match read(&store, true, id) {
        Ok(Some(root)) => Some(root),
        Err(_) | Ok(None) if live => {
            let found = read(&store, false, id)?;
            // Never accept a read whose sidecars SQLite may have recreated.
            if files(&store)?[..3] != before[..3] {
                return Err("store sidecars changed during the read".into());
            }
            found
        }
        Err(why) => return Err(why),
        Ok(None) if before[1].is_some_and(|wal| wal.len > 0) => {
            return Err("store WAL has no shared memory file".into());
        }
        // A miss proves nothing unless the file stayed put. A row read
        // during a checkpoint is still proven by its hash below.
        Ok(None) if files(&store)?[0] != before[0] => {
            return Err("store changed during the read".into());
        }
        Ok(None) => None,
    };
    let root = found.ok_or("no store record")?;
    let path = PathBuf::from(&root);
    if !safe(&path) || layout::worktree_id_of_real_path(&root) != id {
        return Err("store record does not match the worktree".into());
    }
    Ok(path)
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
// The store and its sidecars, each a private regular file with one link.
fn files(store: &Path) -> Result<[Option<File>; 4], Why> {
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

fn read(store: &Path, immutable: bool, id: &str) -> Result<Option<String>, Why> {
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
        let tmp = tempfile::tempdir().unwrap();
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
        let tmp = tempfile::tempdir().unwrap();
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
        assert!(err.contains("unsafe store file"), "{err}");
    }

    #[test]
    fn a_live_wal_row_is_read_beside_its_sidecars_and_a_bare_wal_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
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
        fs::remove_file(common.join("squeal/store.sqlite-shm")).unwrap();
        let err = former_root(&common, &id).unwrap_err();
        assert!(err.contains("no shared memory"), "{err}");
        assert!(!common.join("squeal/store.sqlite-shm").exists());
        drop(writer);
    }
}
