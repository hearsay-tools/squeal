//! `discover.ts` (spec 014 D2): every live daemon of the user, without a registry and without a
//! socket request, the store processes found by the same reads, and the socket files.

use std::fs;
use std::path::Path;

use crate::js::{pattern, string_to_number};
use crate::model::path::{basename, dirname, is_absolute, join};
use crate::model::reads::{NODE_COMMS, names, user_dir};
use crate::model::store_processes::{PsStoreProcess, is_script, store_process_of};
use crate::model::types::{PsPlaces, PsUnknown};
use crate::types::{Access, LockEntry, ProcessRow};
use crate::{ProcessTable, PsSource, ticks_to_ms};

/// `VACANT_LOCK_WAIT_MS` (`daemon/lock-wait.ts`).
pub const VACANT_LOCK_WAIT_MS: f64 = 30_000.0;
/// `SUCCESSOR_LOCK_WAIT_MS` (`presence/stored.ts`).
pub const SUCCESSOR_LOCK_WAIT_MS: f64 = 120_000.0;
/// `btime` is whole seconds, so a process start read from it is up to 1 s early.
const START_MARGIN_MS: f64 = 1_000.0;
/// The `unknown` entry of a lock reading that cannot be read.
const HOLDERS: &str = "daemon lock holders";

/// `FoundDaemon`: one daemon process, found by its command line.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundDaemon {
    pub row: ProcessRow,
    pub script: String,
    pub root: Option<String>,
    pub lock_wait_ms: f64,
    pub version: Option<String>,
    pub harness: Option<String>,
    pub plugins: Option<String>,
    pub marketplace: Option<String>,
    pub worktree_id: Option<String>,
    pub lock_path: Option<String>,
    pub common_dir: Option<String>,
    pub store_path: Option<String>,
    pub holds_lock: Option<bool>,
}

/// `SocketFile`: a `squeal-<id>.sock` file.
#[derive(Debug, Clone, PartialEq)]
pub struct SocketFile {
    pub path: String,
    pub worktree_id: String,
    pub mtime_ms: f64,
    pub daemon_pid: Option<f64>,
    pub listening: Option<bool>,
}

/// `Discovery`.
#[derive(Debug, Clone, PartialEq)]
pub struct Discovery {
    pub daemons: Vec<FoundDaemon>,
    /// `None` where TypeScript leaves `storeProcesses` out: none read.
    pub store_processes: Option<Vec<PsStoreProcess>>,
    pub sockets: Vec<SocketFile>,
    pub unknown: Vec<PsUnknown>,
}

/// `discover`: `locks` is the window's first `/proc/locks` reading.
pub fn discover(
    source: &dyn PsSource,
    table: &ProcessTable,
    places: &PsPlaces,
    locks: Option<&[LockEntry]>,
) -> Discovery {
    let mut unknown = Vec::new();
    if locks.is_none() {
        let why = "they cannot be read: a phase is serving by its heartbeat, or unknown (D10)";
        unknown.push(PsUnknown::new(HOLDERS, why));
    }
    let mut daemons = Vec::new();
    let mut stores = Vec::new();
    for row in table.iter() {
        if !NODE_COMMS.iter().any(|c| row.comm == *c) {
            continue;
        }
        if row.uid.is_some_and(|uid| uid != places.uid) {
            continue;
        }
        let args = source.cmdline(row.pid);
        let at = args.as_deref().and_then(daemon_verb_at);
        if let Some(args) = &args
            && at.is_none()
            && let Some(store) = store_process_of(row.pid, args)
        {
            stores.push(store);
        }
        let (Some(args), Some(at)) = (args, at) else {
            continue;
        };
        let daemon = found(source, row, &args, at, locks);
        if daemon.worktree_id.is_none() {
            let why = match &daemon.root {
                None => "no lock file is open and the root in its arguments is relative".to_owned(),
                Some(root) => format!("no lock file is open and its root {root} cannot be read"),
            };
            let what = format!("daemon {} worktreeId", squeal_json::number(row.pid));
            unknown.push(PsUnknown::new(what, why));
        }
        daemons.push(daemon);
    }
    let sockets = socket_files(source, places, &daemons);
    Discovery {
        daemons,
        store_processes: (!stores.is_empty()).then_some(stores),
        sockets,
        unknown,
    }
}

/// `lockedAgain`: the discovery over the window's two `/proc/locks` readings.
pub fn locked_again(
    source: &dyn PsSource,
    discovery: &Discovery,
    first: Option<&[LockEntry]>,
    second: Option<&[LockEntry]>,
) -> Discovery {
    let both = first.is_some() && second.is_some();
    if first.is_none() && second.is_none() {
        return discovery.clone();
    }
    if both
        && discovery
            .daemons
            .iter()
            .all(|d| d.holds_lock != Some(false))
    {
        return discovery.clone();
    }
    let daemons: Vec<FoundDaemon> = discovery
        .daemons
        .iter()
        .map(|d| {
            let shown = d.holds_lock == Some(true)
                || second.is_some_and(|s| {
                    holds(source, d.row.pid, d.lock_path.as_deref(), Some(s)) == Some(true)
                });
            let held = if shown {
                Some(true)
            } else if both && d.holds_lock == Some(false) {
                Some(false)
            } else {
                None
            };
            FoundDaemon {
                holds_lock: held,
                ..d.clone()
            }
        })
        .collect();
    let sockets = discovery
        .sockets
        .iter()
        .map(|s| match s.daemon_pid {
            None => SocketFile {
                daemon_pid: holder_of(&daemons, &s.worktree_id),
                ..s.clone()
            },
            Some(_) => s.clone(),
        })
        .collect();
    if both {
        return Discovery {
            daemons,
            sockets,
            ..discovery.clone()
        };
    }
    let (lost, read) = if first.is_none() {
        ("first", "second")
    } else {
        ("second", "first")
    };
    let why = format!(
        "the window's {lost} /proc/locks reading cannot be read, so a lock the {read} misses is unknown, not absent: a phase is serving by its heartbeat, or unknown"
    );
    let mut unknown: Vec<PsUnknown> = discovery
        .unknown
        .iter()
        .filter(|u| u.what != HOLDERS)
        .cloned()
        .collect();
    unknown.push(PsUnknown::new(HOLDERS, why));
    // TypeScript's object here has no `storeProcesses`: the store processes are dropped.
    Discovery {
        daemons,
        store_processes: None,
        sockets,
        unknown,
    }
}

/// `ownStartOn`: whether a row's start, `started_at`, is no earlier than the daemon process's
/// start less `START_MARGIN_MS`; `None` without the boot time.
pub fn own_start_on(source: &dyn PsSource) -> impl Fn(&FoundDaemon, f64) -> Option<bool> {
    let boot = source.boot_time();
    let ticks = source.clock_ticks();
    move |daemon, started_at| {
        boot.map(|boot| {
            started_at >= boot + ticks_to_ms(daemon.row.start_ticks, ticks) - START_MARGIN_MS
        })
    }
}

/// `daemonVerbAt`: the index of `daemon` right after the process's own Squeal script.
fn daemon_verb_at(args: &[String]) -> Option<usize> {
    let bare_option = |a: &str| a.starts_with('-') && !a.contains('=');
    for k in 1..args.len() {
        let entry = &args[k - 1];
        if args[k] == "daemon" && is_script(entry) {
            return Some(k);
        }
        let of_node = entry.starts_with('-') || (k >= 2 && bare_option(&args[k - 2]));
        if k >= 2 && !of_node {
            return None;
        }
    }
    None
}

fn found(
    source: &dyn PsSource,
    row: &ProcessRow,
    args: &[String],
    at: usize,
    locks: Option<&[LockEntry]>,
) -> FoundDaemon {
    let script = args[at - 1].clone();
    let root = args.get(at + 1).filter(|g| is_absolute(g)).cloned();
    let from_fd = lock_fd(source.fds(row.pid).as_deref());
    let lock = from_fd.or_else(|| root.as_deref().and_then(lock_of_root));
    let common_dir = lock.as_ref().and_then(|l| l.common_dir.clone());
    let lock_path = lock.as_ref().and_then(|l| l.lock_path.clone());
    let install = install_of(&script);
    FoundDaemon {
        row: row.clone(),
        lock_wait_ms: lock_wait_of(&args[(at + 2).min(args.len())..]),
        version: install.version,
        harness: install.harness,
        plugins: install.plugins,
        marketplace: install.marketplace,
        worktree_id: lock.as_ref().map(|l| l.worktree_id.clone()),
        store_path: common_dir.as_deref().map(store_path_of),
        holds_lock: holds(source, row.pid, lock_path.as_deref(), locks),
        script,
        root,
        lock_path,
        common_dir,
    }
}

/// `lockWaitOf`: the `<ms>` of `--await-lock <ms>`, else a loser's wait.
fn lock_wait_of(options: &[String]) -> f64 {
    let Some(at) = options.iter().position(|o| o == "--await-lock") else {
        return VACANT_LOCK_WAIT_MS;
    };
    let value = options.get(at + 1).map_or("", String::as_str);
    if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) {
        string_to_number(value)
    } else {
        SUCCESSOR_LOCK_WAIT_MS
    }
}

struct LockOf {
    worktree_id: String,
    common_dir: Option<String>,
    lock_path: Option<String>,
}

/// `storePaths(commonDir).database`.
pub fn store_path_of(common_dir: &str) -> String {
    join(&[common_dir, "squeal", "store.sqlite"])
}

/// `lockFileFor`.
pub fn lock_file_for(common_dir: &str, worktree_id: &str) -> String {
    join(&[
        common_dir,
        "squeal",
        "locks",
        &format!("{worktree_id}.sqlite"),
    ])
}

/// `/^[0-9a-f]{16}$/`.
fn is_id(text: &str) -> bool {
    text.len() == 16
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `lockFileParts`: the common dir and worktree id of a `lockFileFor` path.
pub fn lock_file_parts(path: &str) -> Option<(String, String)> {
    let id = basename(path)
        .strip_suffix(".sqlite")
        .filter(|id| is_id(id))?;
    let common_dir = dirname(&dirname(&dirname(path)));
    (lock_file_for(&common_dir, id) == path).then(|| (common_dir, id.to_owned()))
}

/// `lockFd`: the daemon lock among its open files.
fn lock_fd(fds: Option<&[String]>) -> Option<LockOf> {
    fds.unwrap_or(&[]).iter().find_map(|target| {
        lock_file_parts(target).map(|(common_dir, worktree_id)| LockOf {
            worktree_id,
            common_dir: Some(common_dir),
            lock_path: Some(target.clone()),
        })
    })
}

/// `lockOfRoot`: `worktreeIdFor` of the root, and the lock in its common dir.
fn lock_of_root(root: &str) -> Option<LockOf> {
    let worktree_id = squeal_store::layout::worktree_id_for(Path::new(root)).ok()?;
    let common_dir = squeal_store::layout::resolve_common_dir(Path::new(root))
        .ok()?
        .map(|dir| dir.to_string_lossy().into_owned());
    Some(LockOf {
        lock_path: common_dir
            .as_deref()
            .map(|c| lock_file_for(c, &worktree_id)),
        worktree_id,
        common_dir,
    })
}

/// `holds`: a held write lock of `pid` on its lock file; `None` when that cannot be told.
fn holds(
    source: &dyn PsSource,
    pid: f64,
    lock_path: Option<&str>,
    locks: Option<&[LockEntry]>,
) -> Option<bool> {
    let (locks, lock_path) = (locks?, lock_path?);
    let file = source.file_key(Path::new(lock_path));
    Some(locks.iter().any(|l| {
        l.pid == Some(pid)
            && Some(&l.file) == file.as_ref()
            && l.access == Access::Write
            && !l.blocked
    }))
}

struct Install {
    version: Option<String>,
    harness: Option<String>,
    plugins: Option<String>,
    marketplace: Option<String>,
}

fn group(caps: &fancy_regex::Captures<'_, str>, i: usize) -> Option<String> {
    caps.get(i).map(|m| m.as_str().to_owned())
}

/// `installOf`.
fn install_of(script: &str) -> Install {
    let cache = pattern(r"^({DOT}*/\.(claude|codex)/plugins)/cache/([^/]+)/squeal/([^/]+)/");
    if let Ok(Some(caps)) = cache.captures(script) {
        return Install {
            plugins: group(&caps, 1),
            harness: group(&caps, 2),
            marketplace: group(&caps, 3),
            version: group(&caps, 4),
        };
    }
    if let Ok(Some(caps)) = antigravity().captures(script) {
        return Install {
            harness: Some("antigravity".to_owned()),
            version: group(&caps, 2),
            plugins: None,
            marketplace: None,
        };
    }
    let package = pattern(r"/squeal-(pi|opencode)/dist/cli/squeal\.mjs$");
    Install {
        harness: package
            .captures(script)
            .ok()
            .flatten()
            .and_then(|c| group(&c, 1)),
        version: None,
        plugins: None,
        marketplace: None,
    }
}

/// `ANTIGRAVITY_INSTALL`.
fn antigravity() -> fancy_regex::Regex {
    pattern(
        r"^({DOT}*/\.gemini)/(?:config/plugins/squeal|antigravity-cli/plugin_data/squeal/versions/([^/]+))/dist/",
    )
}

/// `antigravityInstalled`: the installed Antigravity plugin's `plugin.json` for a script under
/// `<.gemini>/`, and the version it names; `None` for any other script.
pub fn antigravity_installed(script: &str) -> Option<(String, Option<String>)> {
    let caps = antigravity().captures(script).ok().flatten()?;
    let gemini = caps.get(1)?.as_str();
    let manifest = join(&[gemini, "config", "plugins", "squeal", "plugin.json"]);
    let version = fs::read(&manifest)
        .ok()
        .and_then(|b| squeal_json::parse(&String::from_utf8_lossy(&b)).ok())
        .and_then(|v| v.get("version").and_then(|v| v.as_js_str().cloned()))
        .filter(|v| !v.is_empty())
        .map(|v| v.to_string_lossy().into_owned());
    Some((manifest, version))
}

/// `/^squeal-([0-9a-f]{16})\.sock$/`.
fn socket_worktree_id(name: &str) -> Option<&str> {
    name.strip_prefix("squeal-")
        .and_then(|rest| rest.strip_suffix(".sock"))
        .filter(|id| is_id(id))
}

/// `statSync(path)`'s `ino` and `mtimeMs`.
fn stat_of(path: &str) -> Option<(f64, f64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path).ok()?;
    Some((
        meta.ino() as f64,
        squeal_keys::js::stat_ms(meta.mtime(), meta.mtime_nsec()),
    ))
}

/// `socketFiles`: the `squeal-<id>.sock` files of the runtime dir and of `/tmp/squeal-<uid>`.
fn socket_files(
    source: &dyn PsSource,
    places: &PsPlaces,
    daemons: &[FoundDaemon],
) -> Vec<SocketFile> {
    let listeners = source.unix_listeners();
    let mut dirs: Vec<String> = Vec::new();
    for dir in [places.runtime_dir.clone(), Some(user_dir(places))]
        .into_iter()
        .flatten()
    {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    let mut sockets = Vec::new();
    for dir in dirs {
        for name in names(&dir) {
            let Some(worktree_id) = socket_worktree_id(&name) else {
                continue;
            };
            let path = join(&[&dir, &name]);
            let Some((ino, mtime_ms)) = stat_of(&path) else {
                continue;
            };
            sockets.push(SocketFile {
                daemon_pid: holder_of(daemons, worktree_id),
                listening: listeners
                    .as_ref()
                    .map(|l| l.iter().any(|l| l.file_inode == ino)),
                worktree_id: worktree_id.to_owned(),
                mtime_ms,
                path,
            });
        }
    }
    sockets
}

/// `holderOf`: the live daemon of `worktree_id` that holds its lock; where locks cannot be read,
/// any daemon of it.
fn holder_of(daemons: &[FoundDaemon], worktree_id: &str) -> Option<f64> {
    daemons
        .iter()
        .find(|d| d.worktree_id.as_deref() == Some(worktree_id) && d.holds_lock.unwrap_or(true))
        .map(|d| d.row.pid)
}
