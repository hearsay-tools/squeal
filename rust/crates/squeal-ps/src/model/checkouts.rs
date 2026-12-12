//! `checkouts.ts` (spec 023 D6, row 023-05): the temporary checkouts `squeal ps` lists, with
//! their owner's pid and age, and a `dead-checkout` flag on each whose owner is gone. It reads
//! the markers and the owners' liveness; it writes nothing and removes nothing. The cache holds
//! the checkouts of every repository; the git folder's are read for the current repository only.
//!
//! With it, private ports of what it imports from `src/core/checkout/`: `location.ts`
//! (`cacheCheckoutsRoot`, `gitCheckoutsDir`), `marker.ts` ([`marker`]), `sweep.ts`
//! (`cacheRepositoryDirs`, `listCheckouts`), `commit-identity.ts` ([`identity`]) and `shellWord`
//! (`src/core/text.ts`). What the TypeScript reads of the process is injected
//! ([`CheckoutReads`]): `XDG_CACHE_HOME`, `os.homedir()`, the owners' liveness and
//! `localeCompare`'s collation.

use std::cmp::Ordering;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use squeal_json::JsString;

use crate::model::path::{basename, is_absolute, join};
use crate::model::types::PsPlaces;

#[path = "checkout_identity.rs"]
pub mod identity;
#[path = "checkout_marker.rs"]
pub mod marker;

use identity::{IDENTITY_FAILED, JsPath, commit_identity, node_dirname};
use marker::{
    CheckoutMarker, LeaseHost, OwnerState, owner_of, owner_state, read_marker, tree_path,
};
use squeal_text::words::shell_word;

/// `PsFlag` of a checkout: always `dead-checkout`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsFlag {
    pub flag: &'static str,
    pub reason: JsString,
    /// The command that would end it, its paths quoted for the shell; `None` for a commit
    /// worktree's folder Squeal does not remove (review wave-23 N1).
    pub command: Option<JsString>,
}

/// `PsCheckout` (`shape.ts`).
#[derive(Debug, Clone, PartialEq)]
pub struct PsCheckout {
    /// Its git worktree.
    pub path: String,
    /// The folder that holds the tree, its marker and its run folder.
    pub folder: String,
    /// The rest is from its marker, `None` without one.
    pub commit: Option<JsString>,
    pub common_dir: Option<JsString>,
    /// Its owner's pid: a commit worktree's daemon once it claimed it.
    pub pid: Option<f64>,
    pub created_at: Option<f64>,
    /// `kind: "commit"` with `daemon` (whether its daemon claimed it) for a commit worktree;
    /// `None` where TypeScript leaves both out, for a temporary checkout.
    pub commit_daemon: Option<bool>,
    pub owner: OwnerState,
    pub flags: Vec<PsFlag>,
}

/// What `readCheckouts` reads of its process.
pub struct CheckoutReads<'a> {
    /// `process.env.XDG_CACHE_HOME`; `None` when unset.
    pub xdg_cache_home: Option<&'a str>,
    /// `os.homedir()`, read only when `places.home` is empty.
    pub home_dir: &'a dyn Fn() -> String,
    /// What `leaseProcessAlive` reads of the host.
    pub host: LeaseHost<'a>,
    /// `a.localeCompare(b)`, the default locale's collation, which orders the listing
    /// (`squeal_code::Collation::compare`).
    pub compare: &'a dyn Fn(&str, &str) -> Ordering,
}

/// `ListedCheckout` (`sweep.ts`).
#[derive(Debug, Clone, PartialEq)]
pub struct ListedCheckout {
    pub folder: String,
    pub tree: String,
    /// `None` when the folder holds no readable marker.
    pub marker: Option<CheckoutMarker>,
    /// `Unknown` without a marker.
    pub owner: OwnerState,
}

/// `readCheckouts`: the checkouts under the cache and the current repository's git folder;
/// `repo` keeps the current one's. `Err` holds the message of the error a folder that cannot
/// be listed throws, which the snapshot reports as `checkouts` not read.
pub fn read_checkouts(
    places: &PsPlaces,
    repo: bool,
    reads: &CheckoutReads<'_>,
) -> Result<Vec<PsCheckout>, String> {
    let cache_root = match &places.checkouts_root {
        Some(root) => root.clone(),
        None => cache_checkouts_root(&places.home, reads),
    };
    let mut dirs = cache_repository_dirs(&cache_root)?;
    if let Some(common_dir) = &places.common_dir {
        dirs.push(join(&[common_dir, "squeal", "checkouts"]));
    }
    let current = places.common_dir.as_deref().map(JsString::from);
    Ok(list_checkouts(&dirs, reads)?
        .iter()
        .filter(|c| {
            !repo
                || c.marker
                    .as_ref()
                    .is_some_and(|m| Some(&m.common_dir) == current.as_ref())
        })
        .map(shape_of)
        .collect())
}

/// `cacheCheckoutsRoot({ HOME: home, XDG_CACHE_HOME })` (`location.ts`): `<cache>/squeal/checkouts`.
pub fn cache_checkouts_root(home: &str, reads: &CheckoutReads<'_>) -> String {
    join(&[&cache_home(home, reads), "squeal", "checkouts"])
}

/// `cacheHome`: `$XDG_CACHE_HOME` when absolute; else `~/Library/Caches` on macOS and
/// `~/.cache` elsewhere (`process.platform`, this build's target).
fn cache_home(home: &str, reads: &CheckoutReads<'_>) -> String {
    if let Some(xdg) = reads.xdg_cache_home
        && !xdg.is_empty()
        && is_absolute(xdg)
    {
        return xdg.to_owned();
    }
    let home = if home.is_empty() {
        (reads.home_dir)()
    } else {
        home.to_owned()
    };
    if cfg!(target_os = "macos") {
        join(&[&home, "Library", "Caches"])
    } else {
        join(&[&home, ".cache"])
    }
}

/// `gitCheckoutsDir` (`location.ts`): the checkout folder of the repository whose common dir is
/// `common_dir`, in the git folder.
pub fn git_checkouts_dir(common_dir: &JsString) -> JsString {
    JsPath::text(&join(&[
        JsPath::new(common_dir).as_str(),
        "squeal",
        "checkouts",
    ]))
}

/// `cacheRepositoryDirs` (`sweep.ts`): the checkout dirs of every repository under the cache
/// root (`<root>/<repository id>`).
pub fn cache_repository_dirs(cache_root: &str) -> Result<Vec<String>, String> {
    Ok(entries_of(cache_root)?
        .iter()
        .map(|name| join(&[cache_root, name]))
        .collect())
}

/// `listCheckouts` (`sweep.ts`): the checkout folders in each of `dirs`, by `localeCompare` of
/// the folder; a missing dir holds none.
pub fn list_checkouts(
    dirs: &[String],
    reads: &CheckoutReads<'_>,
) -> Result<Vec<ListedCheckout>, String> {
    let mut listed = Vec::new();
    for dir in dirs {
        for name in entries_of(dir)? {
            let folder = join(&[dir, &name]);
            let marker = read_marker(&folder);
            let owner = marker
                .as_ref()
                .map_or(OwnerState::Unknown, |m| owner_state(m, &reads.host));
            listed.push(ListedCheckout {
                tree: tree_path(&folder),
                folder,
                marker,
                owner,
            });
        }
    }
    listed.sort_by(|a, b| (reads.compare)(&a.folder, &b.folder));
    Ok(listed)
}

/// `entriesOf` (`sweep.ts`): the names of the directories in `dir` (by the entry's own type, a
/// link to one is none), in the order `readdirSync` gives them: libuv's `scandir` sorts them by
/// their bytes (`strcmp`), whatever order the file system lists them in (review wave-3b B3).
/// None when `dir` is missing or no directory. Any other error is the message `readdirSync`
/// throws: `EACCES: permission denied, scandir '<dir>'`.
fn entries_of(dir: &str) -> Result<Vec<String>, String> {
    let scandir = |error: io::Error| -> Result<Vec<String>, String> {
        if error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(ENOTDIR) {
            return Ok(Vec::new());
        }
        let text = squeal_policy::node_error(&error, "scandir", Path::new(dir));
        let text = text.strip_prefix("Error: ").unwrap_or(&text);
        Err(format!("{text} '{dir}'"))
    };
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => return scandir(error),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => return scandir(error),
        };
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            names.push(entry.file_name());
        }
    }
    names.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    Ok(names
        .iter()
        .map(|name| name.to_string_lossy().into_owned())
        .collect())
}

/// `ENOTDIR` on Linux and macOS alike.
const ENOTDIR: i32 = 20;

/// `shapeOf`.
fn shape_of(listed: &ListedCheckout) -> PsCheckout {
    let marker = listed.marker.as_ref();
    let dead = listed.owner == OwnerState::Dead && marker.is_some();
    PsCheckout {
        path: listed.tree.clone(),
        folder: listed.folder.clone(),
        commit: marker.map(|m| m.commit.clone()),
        common_dir: marker.map(|m| m.common_dir.clone()),
        pid: marker.map(|m| owner_of(m).pid),
        created_at: marker.map(|m| m.created_at),
        commit_daemon: marker
            .filter(|m| m.fingerprint.is_some())
            .map(|m| m.daemon.is_some()),
        owner: listed.owner,
        flags: match marker {
            Some(m) if dead => vec![dead_flag(listed, m)],
            _ => Vec::new(),
        },
    }
}

/// `deadFlag` (review wave-23 N1): a commit worktree's folder is never given `rm -rf`. One
/// Squeal made goes through `squeal stop --at`, which removes only what Squeal made; any other
/// gets no command, only the sweep's words.
fn dead_flag(listed: &ListedCheckout, marker: &CheckoutMarker) -> PsFlag {
    let pid = squeal_json::number(owner_of(marker).pid);
    let reason = JsString::from(format!("its owner, pid {pid}, is gone"));
    if marker.fingerprint.is_none() {
        let command = removal(&marker.common_dir, listed);
        return flag(reason, Some(command));
    }
    if commit_identity(&listed.tree).is_none() {
        let reason = JsString::from(format!("its owner, pid {pid}, is gone; {IDENTITY_FAILED}"));
        return flag(reason, None);
    }
    let common = JsPath::new(&marker.common_dir);
    let repo = if basename(common.as_str()) == ".git" {
        JsPath::text(node_dirname(common.as_str()))
    } else {
        JsString::from(listed.tree.as_str())
    };
    let mut command = JsString::from("cd ");
    command.push_js(&shell_word(&repo));
    command.push_str(" && squeal stop --at ");
    command.push_js(&marker.commit);
    flag(reason, Some(command))
}

fn flag(reason: JsString, command: Option<JsString>) -> PsFlag {
    PsFlag {
        flag: "dead-checkout",
        reason,
        command,
    }
}

/// `removal`: what `removeTree` does, as shell commands.
fn removal(common_dir: &JsString, listed: &ListedCheckout) -> JsString {
    let mut git = JsString::from("git -C ");
    git.push_js(&shell_word(common_dir));
    git.push_str(" worktree");
    let tree = shell_word(&JsString::from(listed.tree.as_str()));
    let mut command = git.clone();
    command.push_str(" unlock ");
    command.push_js(&tree);
    command.push_str("; ");
    command.push_js(&git);
    command.push_str(" remove --force ");
    command.push_js(&tree);
    command.push_str("; rm -rf ");
    command.push_js(&shell_word(&JsString::from(listed.folder.as_str())));
    command
}
