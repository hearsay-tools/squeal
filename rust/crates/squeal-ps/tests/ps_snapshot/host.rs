//! A `ps-snapshot.jsonl` case's fixture host, rebuilt under a temp dir as `host.ts` wrote it:
//! the stores first, then the tree, the mtimes and `/proc/locks`; and the second-sample change
//! the wait applies.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use squeal_json::Value;
use squeal_ps::{ProcSource, PsSource};

use crate::common::{number_at, remove_tree, write_entries};
use crate::ps_model::read::{self, field, texts};
use crate::ps_model::store::make_store;

/// `{key:<path>}` as `file_key` names the file, `{ino:<path>}` as its inode (`resolveKeys`).
pub fn resolve(text: &str, base: &Path) -> String {
    use std::os::unix::fs::MetadataExt;
    let keys = ProcSource::new(base);
    let pattern = fancy_regex::Regex::new(r"\{(key|ino):([^}]+)\}").unwrap();
    pattern
        .replace_all(text, |c: &fancy_regex::Captures<'_, str>| {
            let path = base.join(&c[2]);
            if &c[1] == "key" {
                keys.file_key(&path)
                    .unwrap_or_else(|| panic!("no key for {}", &c[2]))
            } else {
                fs::metadata(&path).unwrap().ino().to_string()
            }
        })
        .into_owned()
}

/// `/proc/locks` lines, `None` for `null` (the file is missing).
pub fn nullable_lines(v: &Value, at: &str) -> Option<Vec<String>> {
    (!v.is_null()).then(|| texts(v, at))
}

/// `writeLocksFile`: the lines with their keys, or no file.
pub fn write_locks(base: &Path, lines: Option<&[String]>) {
    let path = base.join("proc/locks");
    match lines {
        None => {
            let _ = fs::remove_file(&path);
        }
        Some(lines) => {
            let text: String = lines
                .iter()
                .map(|l| format!("{}\n", resolve(l, base)))
                .collect();
            fs::write(&path, text).unwrap();
        }
    }
}

fn set_mtime(path: &Path, ms: f64) {
    let at = SystemTime::UNIX_EPOCH + Duration::from_millis(ms as u64);
    let file = fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let times = fs::FileTimes::new().set_accessed(at).set_modified(at);
    file.set_times(times).unwrap();
}

fn stores(base: &Path, v: &Value, at: &str) {
    for (path, rows) in read::object(v, at).iter() {
        let path = path.to_string_lossy();
        let file = base.join(&*path);
        for extra in ["", "-wal", "-shm", "-journal"] {
            let _ = fs::remove_file(format!("{}{extra}", file.display()));
        }
        make_store(&file, rows, &format!("{at}.{path}"));
    }
}

fn mtimes(base: &Path, v: &Value, at: &str) {
    for (path, ms) in read::object(v, at).iter() {
        let path = path.to_string_lossy();
        set_mtime(&base.join(&*path), number_at(ms, &format!("{at}.{path}")));
    }
}

fn tree(base: &Path, v: &Value, at: &str) {
    // A link the change rewrites goes first: a link cannot be written over.
    for (i, e) in read::list(v, at).iter().enumerate() {
        let entry = format!("{at}[{i}]");
        let kind = read::text(field(e, "type", &entry), &format!("{entry}.type"));
        let path = base.join(read::text(
            field(e, "path", &entry),
            &format!("{entry}.path"),
        ));
        if kind == "link" && fs::symlink_metadata(&path).is_ok() {
            remove_tree(&path);
        }
    }
    write_entries(base, v);
}

/// The first-sample host of `input` (filled) under `base`.
pub fn build(base: &Path, input: &Value) {
    // The stores first: closing one removes its `-shm`, which the tree may hold.
    stores(base, field(input, "stores", "input"), "input.stores");
    tree(base, field(input, "tree", "input"), "input.tree");
    mtimes(base, field(input, "mtimes", "input"), "input.mtimes");
    let locks = nullable_lines(field(input, "locks", "input"), "input.locks");
    write_locks(base, locks.as_deref());
}

/// The wait's change, decoded before the command runs: the paths removed, the stores and tree
/// entries written, their mtimes, then the second `/proc/locks` reading.
pub struct Change<'v> {
    removed: Vec<String>,
    stores: &'v Value,
    tree: &'v Value,
    mtimes: &'v Value,
    locks: Option<Vec<String>>,
}

impl<'v> Change<'v> {
    pub fn of(input: &'v Value) -> Self {
        let at = "input.second";
        let change = field(input, "second", "input");
        let checked = |key: &str, check: fn(&Value, &str)| {
            let v = field(change, key, at);
            check(v, &format!("{at}.{key}"));
            v
        };
        Self {
            removed: texts(field(change, "removed", at), &format!("{at}.removed")),
            stores: checked("stores", |v, at| {
                for (path, rows) in read::object(v, at).iter() {
                    read::list(rows, &format!("{at}.{}", path.to_string_lossy()));
                }
            }),
            tree: checked("tree", |v, at| {
                read::list(v, at);
            }),
            mtimes: checked("mtimes", |v, at| {
                for (path, ms) in read::object(v, at).iter() {
                    number_at(ms, &format!("{at}.{}", path.to_string_lossy()));
                }
            }),
            locks: nullable_lines(field(input, "locksAgain", "input"), "input.locksAgain"),
        }
    }

    pub fn apply(&self, base: &Path) {
        let at = "input.second";
        for path in &self.removed {
            remove_tree(&base.join(path));
        }
        stores(base, self.stores, &format!("{at}.stores"));
        tree(base, self.tree, &format!("{at}.tree"));
        mtimes(base, self.mtimes, &format!("{at}.mtimes"));
        write_locks(base, self.locks.as_deref());
    }
}
