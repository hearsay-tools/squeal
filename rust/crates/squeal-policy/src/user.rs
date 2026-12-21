//! The user-level `config.json` of spec 001 D11 Capacity (`loadUserConfig`, `resolveCapacity`
//! and `capacityReader`'s note in `src/core/daemon/user-config.ts`), read under the same loader
//! rules as `squeal.config.json` ([`crate::merge`]). Only the capacity numbers a daemon sizes its
//! host pool from are kept typed; every key's problems are kept for the note, as TypeScript
//! notes them.
//!
//! The file is read once, through one descriptor opened nonblocking, as a regular file of at
//! most 1 MiB (symlinks followed, as `readFileSync` follows them). Two differences from
//! TypeScript, both a problem and the defaults where TypeScript differs: a FIFO or other special
//! file (TypeScript blocks on a FIFO and parses what a device returns), and a file over 1 MiB
//! (TypeScript reads it whole).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use squeal_json::{JsString, Object, Value};

use crate::file::{ConfigFile, node_error, parse_config};
use crate::leaves::{expected, host_idle, positive_integer, when};
use crate::merge::{Rule, Shape, Verdict, load};
use crate::text::{finite, js, number, positive_integer as is_positive_integer, stringify};

#[cfg(test)]
mod tests;

/// The most bytes of the user config read; a larger file is one problem.
pub const USER_CONFIG_LIMIT: u64 = 1 << 20;

/// `DEFAULT_BACKGROUND_SHARE` (spec 021 D18).
const DEFAULT_BACKGROUND_SHARE: f64 = 0.75;

/// What `loadUserConfig` gives a daemon's pool: the capacity numbers, after D11's rules.
#[derive(Debug, Clone, PartialEq)]
pub struct UserConfig {
    /// The file read, as the note names it.
    pub path: PathBuf,
    /// `capacity.hostSlots`: the CPUs less one, at least 1, by default; cut to the CPUs.
    pub host_slots: usize,
    /// `capacity.backgroundShare`, from 0 to 1.
    pub background_share: f64,
    /// `capacity.projects`: each root, normalized, with its cap, the tighter of two spellings.
    pub projects: Vec<(String, f64)>,
    /// Every problem, in the loader's order.
    pub problems: Vec<JsString>,
    /// The line saying `capacity.hostSlots` was cut to the CPUs.
    pub cut: Option<String>,
}

impl UserConfig {
    /// `resolveCapacity(...).projectSlots`: the cap of the repository at `repository_root`, at
    /// most the host's slots; `None` without an entry. Reads the root's real path.
    pub fn project_slots(&self, repository_root: &Path) -> Option<usize> {
        let key = normalize(repository_root);
        let (_, slots) = self.projects.iter().find(|(root, _)| *root == key)?;
        // A positive integer; anything above the host's slots is the host's slots.
        Some(if *slots < self.host_slots as f64 {
            *slots as usize
        } else {
            self.host_slots
        })
    }

    /// `capacityReader`'s note: `<path>: <problems>; the defaults apply in their place` and the
    /// cut line, joined by `; `; `None` when there is nothing to say.
    pub fn note(&self) -> Option<String> {
        let mut said = Vec::new();
        if !self.problems.is_empty() {
            let joined: Vec<String> = self.problems.iter().map(ToString::to_string).collect();
            said.push(format!(
                "{}; the defaults apply in their place",
                joined.join("; ")
            ));
        }
        said.extend(self.cut.clone());
        (!said.is_empty()).then(|| format!("{}: {}", self.path.display(), said.join("; ")))
    }
}

/// `loadUserConfig({ env, cpus })` for the file at `path` (`userConfigPath(env)`). Never fails:
/// a missing file is the defaults, and every other problem is kept.
pub fn load_user_config(path: &Path, cpus: usize) -> UserConfig {
    let default_slots = cpus.saturating_sub(1).max(1);
    let defaults = defaults(default_slots);
    let loaded = load(&read_bounded(path), SHAPE, &defaults);
    let capacity = loaded.value.get("capacity").and_then(Value::as_object);
    let field = |key: &str| capacity.and_then(|c| c.get(key));
    let given = field("hostSlots").and_then(number).unwrap_or(0.0);
    let (host_slots, cut) = if given <= cpus as f64 {
        (given as usize, None)
    } else {
        let line = format!(
            "\"capacity.hostSlots\" {} is above the CPU count, {cpus}; it is cut to {cpus}",
            squeal_json::number(given)
        );
        (cpus, Some(line))
    };
    let background_share = field("backgroundShare")
        .and_then(finite)
        .unwrap_or(DEFAULT_BACKGROUND_SHARE);
    let projects = field("projects")
        .and_then(Value::as_object)
        .map(|kept| {
            kept.iter()
                .filter_map(|(root, entry)| Some((root.to_string(), number(&entry["slots"])?)))
                .collect()
        })
        .unwrap_or_default();
    UserConfig {
        path: path.to_owned(),
        host_slots,
        background_share,
        projects,
        problems: loaded.problems,
        cut,
    }
}

fn defaults(host_slots: usize) -> Object {
    let mut capacity = Object::new();
    capacity.insert("hostSlots", Value::Int(host_slots as i64));
    capacity.insert("projects", Value::Object(Object::new()));
    capacity.insert("groupSlotScope", Value::String("repository".into()));
    capacity.insert("backgroundShare", Value::Real(DEFAULT_BACKGROUND_SHARE));
    let mut runner = Object::new();
    runner.insert("hostIdleMinutes", Value::Null);
    let mut out = Object::new();
    out.insert("capacity", Value::Object(capacity));
    out.insert("runner", Value::Object(runner));
    out
}

/// `SHAPE` of `user-config.ts`.
static SHAPE: Shape = &[
    (
        "capacity",
        Rule::Shape(&[
            ("hostSlots", Rule::Leaf(positive_integer)),
            ("projects", Rule::Leaf(projects)),
            ("groupSlotScope", Rule::Leaf(group_slot_scope)),
            ("backgroundShare", Rule::Leaf(background_share)),
        ]),
    ),
    // Not `orNull`: the problem does not add ", or null" (`user-config.ts`).
    (
        "runner",
        Rule::Shape(&[("hostIdleMinutes", Rule::Leaf(host_idle_minutes))]),
    ),
];

fn host_idle_minutes(v: &Value) -> Verdict {
    if v.is_null() {
        Verdict::Fits
    } else {
        host_idle(v)
    }
}

/// `capacity.groupSlotScope` (spec 019 D3): `"user"` or `"repository"`.
fn group_slot_scope(v: &Value) -> Verdict {
    let ok = v
        .as_js_str()
        .is_some_and(|s| *s == "user" || *s == "repository");
    when(ok, "one of \"user\", \"repository\"")
}

/// `isBackgroundShare`: a finite number from 0 to 1.
fn background_share(v: &Value) -> Verdict {
    when(
        finite(v).is_some_and(|x| (0.0..=1.0).contains(&x)),
        "a number from 0 to 1",
    )
}

/// `capacity.projects`: a bad entry is one problem and is left out; two spellings of one root
/// keep the tighter cap.
fn projects(value: &Value) -> Verdict {
    let Some(given) = value.as_object() else {
        return expected("an object from repository root path to { \"slots\": n }");
    };
    let mut kept = Object::new();
    let mut problems = Vec::new();
    for (root, entry) in given.iter() {
        let at = js!("\"capacity.projects[", root, "]\"");
        if !root.to_string().starts_with('/') {
            problems.push(js!(at, " must name an absolute path; it is left out"));
            continue;
        }
        if let Some(why) = entry_problem(entry) {
            problems.push(js!(at, " ", why, "; it is left out"));
            continue;
        }
        let slots = number(&entry["slots"]).unwrap_or(0.0);
        let key = normalize(Path::new(&root.to_string()));
        let tighter = match kept.get(key.as_str()).and_then(|e| number(&e["slots"])) {
            Some(had) if had < slots => had,
            _ => slots,
        };
        let mut cap = Object::new();
        cap.insert("slots", Value::Real(tighter));
        kept.insert(key.as_str(), Value::Object(cap));
    }
    Verdict::Kept(Value::Object(kept), problems)
}

fn entry_problem(entry: &Value) -> Option<String> {
    let Some(fields) = entry.as_object() else {
        return Some(format!(
            "must be {{ \"slots\": n }}, got {}",
            stringify(entry)
        ));
    };
    if let Some((unknown, _)) = fields.iter().find(|(key, _)| *key != "slots") {
        return Some(format!("has unknown key \"{unknown}\""));
    }
    let slots = fields.get("slots");
    if slots.is_some_and(is_positive_integer) {
        return None;
    }
    let got = slots.map_or_else(|| "undefined".to_owned(), stringify);
    Some(format!("\"slots\" must be a positive integer, got {got}"))
}

/// `normalize` of `user-config.ts`: the real path when it resolves, else `path.resolve`.
fn normalize(path: &Path) -> String {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| resolve(path));
    real.to_string_lossy().into_owned()
}

/// `path.resolve` of an absolute path: `.` and `..` by text, no trailing slash.
fn resolve(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// The file through one nonblocking descriptor: missing (`isMissing`, a directory included) is
/// [`ConfigFile::Missing`]; a special file or one over [`USER_CONFIG_LIMIT`] is unreadable.
fn read_bounded(path: &Path) -> ConfigFile {
    use rustix::fs::{Mode, OFlags, open};
    use rustix::io::Errno;
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = match open(path, flags, Mode::empty()) {
        Err(Errno::NOENT | Errno::NOTDIR | Errno::ISDIR) => return ConfigFile::Missing,
        Err(e) => {
            let error = std::io::Error::from_raw_os_error(e.raw_os_error());
            return ConfigFile::Unreadable(node_error(&error, "open", path));
        }
        Ok(fd) => File::from(fd),
    };
    let kind = match file.metadata() {
        Ok(meta) => meta.file_type(),
        Err(e) => return ConfigFile::Unreadable(node_error(&e, "fstat", path)),
    };
    if kind.is_dir() {
        // `readFileSync` of a directory throws `EISDIR`, which `isMissing` counts as missing.
        return ConfigFile::Missing;
    }
    if !kind.is_file() {
        return ConfigFile::Unreadable(format!("{} is not a regular file", path.display()));
    }
    let mut bytes = Vec::new();
    if let Err(e) = file.take(USER_CONFIG_LIMIT + 1).read_to_end(&mut bytes) {
        return ConfigFile::Unreadable(node_error(&e, "read", path));
    }
    if bytes.len() as u64 > USER_CONFIG_LIMIT {
        return ConfigFile::Unreadable(format!("{} is larger than 1 MiB", path.display()));
    }
    parse_config(&bytes)
}
