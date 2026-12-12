//! `test/contracts/ps-model/ps-model.jsonl`: the golden, its placeholders, its fixture hosts
//! and stores, and an exact comparison of values that names the first difference by its path.

#![allow(dead_code)] // Shared with no other binary; each part is used by `model.rs`.

pub mod checkouts;
pub mod containers;
pub mod json;
pub mod mutate;
pub mod read;
pub mod store;

use std::fs;
use std::path::Path;

use fancy_regex::Regex;
use squeal_json::Value;
use squeal_ps::model::types::PsPlaces;
use squeal_ps::{
    HostReading, LockEntry, MemoryKind, ProcessMemory, ProcessTable, PsPlatform, PsSource,
    TableError, UnixListener,
};
use squeal_store::layout::worktree_id_of_real_path;

use crate::common::number;

/// The header, then one case per line.
pub fn golden() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/contracts/ps-model/ps-model.jsonl"
    );
    let text = fs::read_to_string(path).expect("ps-model.jsonl");
    let mut lines = text
        .lines()
        .map(|line| squeal_json::parse(line).expect("a JSON line"));
    let header = lines.next().expect("a header");
    assert_eq!(header["contract"], "squeal-ps-model");
    lines.collect()
}

/// `value` with `$FIXTURE`, `$UID` and `$ID(<root>)` filled in for this run.
pub fn fill(value: &Value, base: &Path, uid: f64) -> Value {
    let base = base.to_str().expect("a UTF-8 temp dir");
    let text = squeal_json::to_string(value)
        .replace("$FIXTURE", base)
        .replace("$UID", &uid.to_string());
    let ids = Regex::new(r"\$ID\(([^)]*)\)").unwrap();
    let text = ids.replace_all(&text, |c: &fancy_regex::Captures<'_, str>| {
        worktree_id_of_real_path(&format!("{base}/{}", &c[1]))
    });
    squeal_json::parse(&text).expect("a filled line")
}

/// `value` with this run's host, uid and worktree ids as the golden writes them
/// (`placeheld` in `host.ts`).
pub fn placeheld(value: &Value, base: &Path, uid: f64, roots: &[String]) -> Value {
    let base = base.to_str().unwrap();
    let mut text = squeal_json::to_string(value).replace(base, "$FIXTURE");
    for at in ["$FIXTURE/", "\"", "{key:"] {
        text = text.replace(
            &format!("{at}tmp/squeal-{uid}"),
            &format!("{at}tmp/squeal-$UID"),
        );
    }
    for root in roots {
        let id = worktree_id_of_real_path(&format!("{base}/{root}"));
        text = text.replace(&id, &format!("$ID({root})"));
    }
    squeal_json::parse(&text).expect("a placeheld value")
}

/// `None` when `actual` is `expected`, else the path of the first difference and both values.
/// Numbers compare as JavaScript holds them (`1` and `1.0` are one), tagged ones by tag; an
/// object's keys compare as a set.
pub fn differs(actual: &Value, expected: &Value, path: &str) -> Option<String> {
    let numeric = |v: &Value| match v {
        Value::Int(_) | Value::Real(_) => Some(number(v)),
        _ => None,
    };
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            for (k, ev) in e.iter() {
                let k = k.to_string_lossy();
                let Some(av) = a.get(&k) else {
                    return Some(format!("{path}.{k}: missing, expected {ev:?}"));
                };
                if let Some(d) = differs(av, ev, &format!("{path}.{k}")) {
                    return Some(d);
                }
            }
            a.iter()
                .find(|(k, _)| e.get(&k.to_string_lossy()).is_none())
                .map(|(k, v)| format!("{path}.{}: not expected, is {v:?}", k.to_string_lossy()))
        }
        (Value::Array(a), Value::Array(e)) => {
            for (i, (av, ev)) in a.iter().zip(e).enumerate() {
                if let Some(d) = differs(av, ev, &format!("{path}[{i}]")) {
                    return Some(d);
                }
            }
            (a.len() != e.len()).then(|| format!("{path}: {} items, expected {}", a.len(), e.len()))
        }
        _ => match (numeric(actual), numeric(expected)) {
            (Some(a), Some(e)) if a == e => None,
            (None, None) if actual == expected => None,
            _ => Some(format!("{path}: {actual:?}, expected {expected:?}")),
        },
    }
}

fn text_at(v: &Value, key: &str, at: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s
            .as_str()
            .unwrap_or_else(|| panic!("{at}.{key}: a lone surrogate"))
            .to_owned(),
        other => panic!("{at}.{key}: not text: {other:?}"),
    }
}

fn nullable_at(v: &Value, key: &str, at: &str) -> Option<String> {
    match v.get(key) {
        Some(Value::Null) => None,
        Some(Value::String(_)) => Some(text_at(v, key, at)),
        other => panic!("{at}.{key}: not text or null: {other:?}"),
    }
}

fn optional_at(v: &Value, key: &str, at: &str) -> Option<String> {
    v.get(key).map(|_| text_at(v, key, at))
}

/// The case's places (filled), its uid `"self"` this run's.
pub fn places(v: &Value, uid: f64) -> PsPlaces {
    let at = "input.places";
    // `"self"`: this run's uid; `"other"`: the next, another user's (review wave-3b N2).
    let uid = match read::text(read::field(v, "uid", at), &format!("{at}.uid")).as_str() {
        "self" => uid,
        "other" => uid + 1.0,
        given => panic!("{at}.uid: neither \"self\" nor \"other\": {given:?}"),
    };
    PsPlaces {
        uid,
        home: text_at(v, "home", at),
        user_config: text_at(v, "userConfig", at),
        runtime_dir: nullable_at(v, "runtimeDir", at),
        temp_dir: text_at(v, "tempDir", at),
        common_dir: nullable_at(v, "commonDir", at),
        checkouts_root: optional_at(v, "checkoutsRoot", at),
        remote_machines: optional_at(v, "remoteMachines", at),
    }
}

/// `withoutLocks` (`test/ps/fixture-stores.ts`): no fds, locks, keys or `ss`; a table read
/// drops `since`, as its TypeScript does.
pub struct WithoutLocks<S>(pub S);

/// A table with no children's times, as macOS gives (`measure-cases.ts`).
pub struct WithoutChildTicks<S>(pub S);

/// `withoutMarks` (`host.ts`): a platform that reads no marks (D10), as macOS's.
pub struct WithoutMarks(pub Box<dyn PsSource>);

impl PsSource for WithoutMarks {
    fn platform(&self) -> PsPlatform {
        self.0.platform()
    }
    fn memory_kind(&self) -> MemoryKind {
        self.0.memory_kind()
    }
    fn reads_marks(&self) -> bool {
        false
    }
    fn clock_ticks(&self) -> f64 {
        self.0.clock_ticks()
    }
    fn boot_time(&self) -> Option<f64> {
        self.0.boot_time()
    }
    fn process_table(
        &self,
        pids: Option<&[f64]>,
        since: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError> {
        self.0.process_table(pids, since)
    }
    fn cmdline(&self, pid: f64) -> Option<Vec<String>> {
        self.0.cmdline(pid)
    }
    fn mark_of(&self, _pid: f64) -> Option<String> {
        None
    }
    fn memory(&self, pid: f64) -> Option<ProcessMemory> {
        self.0.memory(pid)
    }
    fn fds(&self, pid: f64) -> Option<Vec<String>> {
        self.0.fds(pid)
    }
    fn locks(&self) -> Option<Vec<LockEntry>> {
        self.0.locks()
    }
    fn file_key(&self, path: &Path) -> Option<String> {
        self.0.file_key(path)
    }
    fn unix_listeners(&self) -> Option<Vec<UnixListener>> {
        self.0.unix_listeners()
    }
    fn pid_namespace(&self) -> Option<String> {
        self.0.pid_namespace()
    }
    fn host(&self) -> HostReading {
        self.0.host()
    }
}

macro_rules! through {
    () => {
        fn platform(&self) -> PsPlatform {
            self.0.platform()
        }
        fn memory_kind(&self) -> MemoryKind {
            self.0.memory_kind()
        }
        fn reads_marks(&self) -> bool {
            self.0.reads_marks()
        }
        fn clock_ticks(&self) -> f64 {
            self.0.clock_ticks()
        }
        fn boot_time(&self) -> Option<f64> {
            self.0.boot_time()
        }
        fn cmdline(&self, pid: f64) -> Option<Vec<String>> {
            self.0.cmdline(pid)
        }
        fn mark_of(&self, pid: f64) -> Option<String> {
            self.0.mark_of(pid)
        }
        fn memory(&self, pid: f64) -> Option<ProcessMemory> {
            self.0.memory(pid)
        }
        fn pid_namespace(&self) -> Option<String> {
            self.0.pid_namespace()
        }
        fn host(&self) -> HostReading {
            self.0.host()
        }
    };
}

impl<S: PsSource> PsSource for WithoutLocks<S> {
    through!();
    fn process_table(
        &self,
        pids: Option<&[f64]>,
        _since: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError> {
        self.0.process_table(pids, None)
    }
    fn fds(&self, _pid: f64) -> Option<Vec<String>> {
        None
    }
    fn locks(&self) -> Option<Vec<LockEntry>> {
        None
    }
    fn file_key(&self, _path: &Path) -> Option<String> {
        None
    }
    fn unix_listeners(&self) -> Option<Vec<UnixListener>> {
        None
    }
}

impl<S: PsSource> PsSource for WithoutChildTicks<S> {
    through!();
    fn process_table(
        &self,
        pids: Option<&[f64]>,
        since: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError> {
        let table = self.0.process_table(pids, since)?;
        let mut unread = ProcessTable::new();
        for row in table.iter() {
            let mut row = row.clone();
            row.child_ticks = None;
            unread.insert(row);
        }
        Ok(unread)
    }
    fn fds(&self, pid: f64) -> Option<Vec<String>> {
        self.0.fds(pid)
    }
    fn locks(&self) -> Option<Vec<LockEntry>> {
        self.0.locks()
    }
    fn file_key(&self, path: &Path) -> Option<String> {
        self.0.file_key(path)
    }
    fn unix_listeners(&self) -> Option<Vec<UnixListener>> {
        self.0.unix_listeners()
    }
}
