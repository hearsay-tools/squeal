//! The golden file, the fixture trees it describes, and the JSON forms of `squeal-ps`'s values
//! as `test/contracts/ps-source/generate.ts` writes them.

#![allow(dead_code)] // Each test binary uses its own part.

pub mod darwin;
pub mod steps;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use squeal_json::{Object, Value};
use squeal_ps::{HostReading, LockEntry, ProcessRow};

/// `test/contracts/ps-source/ps-source.jsonl`: the header, then one case per line.
pub fn golden() -> (Value, Vec<Value>) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/contracts/ps-source/ps-source.jsonl"
    );
    let text = fs::read_to_string(path).expect("ps-source.jsonl");
    let mut lines = text
        .lines()
        .map(|line| squeal_json::parse(line).expect("a JSON line"));
    let header = lines.next().expect("a header");
    assert_eq!(header["contract"], "squeal-ps-source");
    (header, lines.collect())
}

/// A directory under the system's temp dir, given back and removed on drop, modes and all.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(label: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "squeal-ps-{label}-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        remove_tree(&path);
        fs::create_dir_all(&path).unwrap();
        Self(fs::canonicalize(&path).unwrap())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        remove_tree(&self.0);
    }
}

/// Gives the owner every bit back under `path`, then removes it.
pub fn remove_tree(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fn open(dir: &Path) {
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() => open(&path),
                Ok(meta) if !meta.file_type().is_symlink() => {
                    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
                }
                _ => {}
            }
        }
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => {
            open(path);
            let _ = fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = fs::remove_file(path);
        }
        Err(_) => {}
    }
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

/// A recorded command output, `parent[key]`: `null` is `None` (the command failed), text is
/// `Some`; a missing field or any other type is an error naming `path` (review wave-3 B2).
pub fn nullable_text(parent: &Value, key: &str, path: &str) -> Result<Option<String>, String> {
    let Value::Object(object) = parent else {
        return Err(format!("{path}: its parent is not an object: {parent:?}"));
    };
    match object.get(key) {
        None => Err(format!("{path}: missing")),
        Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => text
            .as_str()
            .map(|t| Some(t.to_owned()))
            .ok_or_else(|| format!("{path}: text with a lone surrogate: {text:?}")),
        Some(other) => Err(format!("{path}: not text or null: {other:?}")),
    }
}

/// [`nullable_text`], failing the test on an error.
pub fn output_text(parent: &Value, key: &str, path: &str) -> Option<String> {
    nullable_text(parent, key, path).unwrap_or_else(|e| panic!("{e}"))
}

fn text<'v>(v: &'v Value, key: &str) -> &'v str {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} is not a string: {:?}", v[key]))
}

/// `writeEntries`: directories, files and links in order, then the modes, deepest first.
pub fn write_entries(root: &Path, entries: &Value) {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    let entries = entries.as_array().expect("entries");
    // Exactly one of `hex` and `key` (`text` or `target`), as a string.
    let bytes = |e: &Value, key: &str| match (e.get("hex"), e.get(key)) {
        (Some(_), None) => hex(text(e, "hex")),
        (None, Some(_)) => text(e, key).as_bytes().to_vec(),
        _ => panic!("entry {e:?} needs exactly one of hex and {key}"),
    };
    for e in entries {
        let path = root.join(text(e, "path"));
        match text(e, "type") {
            "dir" => fs::create_dir_all(&path).unwrap(),
            "file" => fs::write(&path, bytes(e, "text")).unwrap(),
            "link" => {
                let target = bytes(e, "target");
                std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(&target), &path).unwrap();
            }
            other => panic!("unknown entry type {other}"),
        }
    }
    for e in entries.iter().rev() {
        if let Some(mode) = e.get("mode") {
            let mode = number(mode) as u32;
            fs::set_permissions(root.join(text(e, "path")), fs::Permissions::from_mode(mode))
                .unwrap();
        }
    }
}

/// A number as the golden writes it: plain, or `{"$number": "NaN" | "Infinity" | "-Infinity" |
/// "-0"}`. Anything else fails.
pub fn number(v: &Value) -> f64 {
    number_at(v, "a number")
}

/// [`number`], a failure naming `at`, the value's path (review wave-3b B1).
pub fn number_at(v: &Value, at: &str) -> f64 {
    match v {
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        Value::Object(o) if o.len() == 1 => match o.get("$number").and_then(Value::as_str) {
            Some("NaN") => f64::NAN,
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            Some("-0") => -0.0,
            other => panic!("{at}: not a tagged number: {other:?}"),
        },
        other => panic!("{at}: not a number: {other:?}"),
    }
}

/// `x` as the golden writes it.
pub fn num(x: f64) -> Value {
    let tag = if x.is_nan() {
        "NaN"
    } else if x == f64::INFINITY {
        "Infinity"
    } else if x == f64::NEG_INFINITY {
        "-Infinity"
    } else if x == 0.0 && x.is_sign_negative() {
        "-0"
    } else {
        return Value::Real(x);
    };
    obj([("$number", Value::from(tag))])
}

pub fn opt(x: Option<f64>) -> Value {
    x.map_or(Value::Null, num)
}

pub fn obj<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Object(entries.into_iter().collect::<Object>())
}

pub fn strings(values: Option<Vec<String>>) -> Value {
    values.map_or(Value::Null, |v| {
        Value::Array(v.into_iter().map(Value::from).collect())
    })
}

/// A row, its uid through `uid`.
pub fn row(r: &ProcessRow, uid: impl Fn(Option<f64>) -> Value) -> Value {
    obj([
        ("pid", num(r.pid)),
        ("ppid", num(r.ppid)),
        ("comm", Value::from(&r.comm)),
        ("state", r.state.as_ref().map_or(Value::Null, Value::from)),
        ("startTicks", num(r.start_ticks)),
        ("cpuTicks", num(r.cpu_ticks)),
        ("childTicks", opt(r.child_ticks)),
        ("nice", num(r.nice)),
        ("uid", uid(r.uid)),
    ])
}

pub fn lock(l: &LockEntry) -> Value {
    let mut o: Object = [
        ("kind", Value::from(l.kind.as_str())),
        ("access", Value::from(l.access.as_str())),
        ("pid", opt(l.pid)),
        ("file", Value::from(l.file.as_str())),
        ("blocked", Value::Bool(l.blocked)),
    ]
    .into_iter()
    .collect();
    if let Some(range) = l.range {
        o.insert("start", num(range.start));
        o.insert("end", opt(range.end));
    }
    Value::Object(o)
}

pub fn host(h: &HostReading) -> Value {
    obj([
        (
            "load",
            h.load.map_or(Value::Null, |l| {
                Value::Array(l.into_iter().map(num).collect())
            }),
        ),
        ("cpuPressure", opt(h.cpu_pressure)),
        (
            "memoryPressure",
            h.memory_pressure.map_or(Value::Null, |p| {
                obj([("some", num(p.some)), ("full", num(p.full))])
            }),
        ),
        ("memTotal", opt(h.mem_total)),
        ("memAvailable", opt(h.mem_available)),
        ("swapTotal", opt(h.swap_total)),
        ("swapUsed", opt(h.swap_used)),
        (
            "cpuTime",
            h.cpu_time.map_or(Value::Null, |t| {
                obj([("busy", num(t.busy)), ("total", num(t.total))])
            }),
        ),
        ("cpus", num(h.cpus)),
    ])
}
