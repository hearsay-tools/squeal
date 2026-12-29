//! The user-level `config.json` of spec 001 D11 Capacity (`loadUserConfig`, `resolveCapacity`
//! and `capacityReader`'s note in `src/core/daemon/user-config.ts`), read under the same loader
//! rules as `squeal.config.json` ([`crate::merge`]). Only the capacity numbers a daemon sizes its
//! host pool from are kept typed; every key's problems are kept for the note, as TypeScript
//! notes them.
//!
//! The file is read once, through one descriptor opened nonblocking ([`read`]). Missing,
//! unreadable and malformed files keep TypeScript's defaults and note. A FIFO, a device or a file
//! past [`MAX_BYTES`] is refused with an error (032 D16, decision 25924).

use std::io;
use std::path::{Path, PathBuf};

use squeal_json::{JsString, Object, Value};

use crate::file::ConfigFile;
use crate::leaves::{host_idle, positive_integer, when};
use crate::merge::{Rule, Shape, Verdict, load};
use crate::text::{finite, number};

mod apply;
mod cursor;
pub(crate) use cursor::setting;
mod projects;
mod read;
mod source;
mod stringify;

pub use read::MAX_BYTES;

#[cfg(test)]
mod agreement_tests;
#[cfg(test)]
mod deep_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod test_dir;
#[cfg(test)]
mod tests;

/// `DEFAULT_BACKGROUND_SHARE` (spec 021 D18).
const DEFAULT_BACKGROUND_SHARE: f64 = 0.75;

/// What `loadUserConfig` gives a daemon's pool: the capacity numbers, after D11's rules.
#[derive(Debug, Clone, PartialEq)]
pub struct UserConfig {
    /// The file read, as the note names it.
    pub path: PathBuf,
    /// `capacity.hostSlots`: the CPUs less one, at least 1, by default; cut to the CPUs.
    pub host_slots: usize,
    /// `capacity.groupSlotScope: "user"`. Otherwise each clone has its own slots.
    pub user_group_slots: bool,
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
        let key = projects::normalize(repository_root);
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

/// `loadUserConfig({ env, cpus })` for the file at `path` (`userConfigPath(env)`): a missing file
/// is the defaults, and an unreadable or malformed one is the defaults and its problems, as in
/// TypeScript. The error is a refusal to guess host limits: the file is a FIFO or a device, or
/// is larger than [`MAX_BYTES`], or could not be held in memory. Its text names the path, the
/// reason and a remedy, and quotes nothing from the file.
pub fn load_user_config(path: &Path, cpus: usize) -> io::Result<UserConfig> {
    load_within(path, cpus, MAX_BYTES)
}

/// [`load_user_config`] with `limit` in place of [`MAX_BYTES`].
fn load_within(path: &Path, cpus: usize, limit: u64) -> io::Result<UserConfig> {
    let file = match read::read(path, limit)? {
        read::Read::Missing => ConfigFile::Missing,
        read::Read::Unreadable(error) => ConfigFile::Unreadable(error),
        read::Read::Bytes(bytes) => match source::source(path, &bytes)? {
            source::Source::File(file) => file,
            source::Source::Object(applied) => return Ok(config(path, cpus, applied)),
        },
    };
    // Every other state is the defaults and at most one problem, worded by the shared loader.
    let loaded = load(&file, SHAPE, &defaults(default_slots(cpus)));
    let applied = apply::Applied {
        problems: loaded.problems,
        ..apply::Applied::default()
    };
    Ok(config(path, cpus, applied))
}

/// D11's numbers from what the file set, the defaults in place of the rest.
fn config(path: &Path, cpus: usize, applied: apply::Applied) -> UserConfig {
    let given = applied
        .kept("capacity.hostSlots")
        .and_then(number)
        .unwrap_or(default_slots(cpus) as f64);
    let (host_slots, cut) = if given <= cpus as f64 {
        (given as usize, None)
    } else {
        let line = format!(
            "\"capacity.hostSlots\" {} is above the CPU count, {cpus}; it is cut to {cpus}",
            squeal_json::number(given)
        );
        (cpus, Some(line))
    };
    let background_share = applied
        .kept("capacity.backgroundShare")
        .and_then(finite)
        .unwrap_or(DEFAULT_BACKGROUND_SHARE);
    UserConfig {
        path: path.to_owned(),
        host_slots,
        user_group_slots: applied
            .kept("capacity.groupSlotScope")
            .is_some_and(|v| *v == "user"),
        background_share,
        projects: applied.projects.0,
        problems: applied.problems,
        cut,
    }
}

/// D11: the CPUs less one, at least 1.
fn default_slots(cpus: usize) -> usize {
    cpus.saturating_sub(1).max(1)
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
            ("projects", Rule::Leaf(projects_object)),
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

/// `capacity.projects`: an object, read entry by entry ([`projects`]); anything else keeps the
/// default.
fn projects_object(v: &Value) -> Verdict {
    when(
        v.as_object().is_some(),
        "an object from repository root path to { \"slots\": n }",
    )
}
