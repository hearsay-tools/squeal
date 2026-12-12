//! A `ps-snapshot.jsonl` case's fixture host, rebuilt under a temp dir as `host.ts` wrote it:
//! the stores first, then the tree, the mtimes and `/proc/locks`; and the second-sample change
//! the wait applies. Both are decoded in full before anything is written or run.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use squeal_json::Value;
use squeal_ps::{ProcSource, PsSource};

use crate::common::entries::{self, Entry, Kind};
use crate::common::{number_at, remove_tree};
use crate::ps_model::read::{self, field, texts};
use crate::ps_model::store::{StoreRow, make_store_of, store_rows};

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

/// The stores at `at` (`{<path>: rows}`), decoded in full.
type Stores = Vec<(String, Vec<StoreRow>)>;

fn stores_of(v: &Value, at: &str) -> Stores {
    read::object(v, at)
        .iter()
        .map(|(path, rows)| {
            let path = path.to_string_lossy().into_owned();
            let rows = store_rows(rows, &format!("{at}.{path}"));
            (path, rows)
        })
        .collect()
}

fn write_stores(base: &Path, stores: &Stores) {
    for (path, rows) in stores {
        let file = base.join(path);
        for extra in ["", "-wal", "-shm", "-journal"] {
            let _ = fs::remove_file(format!("{}{extra}", file.display()));
        }
        make_store_of(&file, rows);
    }
}

/// The mtimes at `at` (`{<path>: ms}`), decoded in full.
fn mtimes_of(v: &Value, at: &str) -> Vec<(String, f64)> {
    read::object(v, at)
        .iter()
        .map(|(path, ms)| {
            let path = path.to_string_lossy().into_owned();
            let ms = number_at(ms, &format!("{at}.{path}"));
            (path, ms)
        })
        .collect()
}

fn write_mtimes(base: &Path, mtimes: &[(String, f64)]) {
    for (path, ms) in mtimes {
        set_mtime(&base.join(path), *ms);
    }
}

fn write_tree(base: &Path, tree: &[Entry]) {
    // A link the change rewrites goes first: a link cannot be written over.
    for e in tree {
        let path = base.join(&e.path);
        if matches!(e.kind, Kind::Link(_)) && fs::symlink_metadata(&path).is_ok() {
            remove_tree(&path);
        }
    }
    entries::write(base, tree);
}

/// One sample's writes, decoded in full before any is made (review wave-3c B4): the stores,
/// the tree and the mtimes at `<at>.stores`, `<at>.tree` and `<at>.mtimes`.
struct Writes {
    stores: Stores,
    tree: Vec<Entry>,
    mtimes: Vec<(String, f64)>,
}

impl Writes {
    fn of(v: &Value, at: &str) -> Self {
        Self {
            stores: stores_of(field(v, "stores", at), &format!("{at}.stores")),
            tree: entries::entries(field(v, "tree", at), &format!("{at}.tree")),
            mtimes: mtimes_of(field(v, "mtimes", at), &format!("{at}.mtimes")),
        }
    }

    /// The stores first: closing one removes its `-shm`, which the tree may hold.
    fn write(&self, base: &Path) {
        write_stores(base, &self.stores);
        write_tree(base, &self.tree);
        write_mtimes(base, &self.mtimes);
    }
}

/// A case's two samples, decoded in full before the first is written: the first-sample host,
/// and the wait's change (the paths removed, the stores and tree entries written, their mtimes,
/// then the second `/proc/locks` reading).
pub struct Host {
    first: Writes,
    locks: Option<Vec<String>>,
    removed: Vec<String>,
    second: Writes,
    locks_again: Option<Vec<String>>,
}

impl Host {
    pub fn of(input: &Value) -> Self {
        Self {
            first: Writes::of(input, "input"),
            locks: nullable_lines(field(input, "locks", "input"), "input.locks"),
            removed: texts(
                field(field(input, "second", "input"), "removed", "input.second"),
                "input.second.removed",
            ),
            second: Writes::of(field(input, "second", "input"), "input.second"),
            locks_again: nullable_lines(field(input, "locksAgain", "input"), "input.locksAgain"),
        }
    }

    /// The first-sample host under `base`.
    pub fn build(&self, base: &Path) {
        self.first.write(base);
        write_locks(base, self.locks.as_deref());
    }

    /// The wait's change.
    pub fn change(&self, base: &Path) {
        for path in &self.removed {
            remove_tree(&base.join(path));
        }
        self.second.write(base);
        write_locks(base, self.locks_again.as_deref());
    }
}
