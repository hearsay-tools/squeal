//! `checkouts` cases (`checkouts-cases.ts`): the fixture tree is rebuilt under a temp dir and
//! `read_checkouts` reads it with the case's `XDG_CACHE_HOME`, signal 0 answering by the case's
//! `signals`, the case's PID namespace as the host's, and `localeCompare` as the case's
//! recorded `collation` (review wave-3b B3). No lease names the case's namespace, so a lease
//! with one is unknown without a stat read. `home/$CACHE` is the home's cache folder on this
//! platform: `.cache`, or `Library/Caches` on macOS (review wave-3b B4).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use squeal_json::Value;
use squeal_ps::model::checkouts::marker::{LeaseHost, ProcStat};
use squeal_ps::model::checkouts::{CheckoutReads, PsCheckout, PsFlag, read_checkouts};

use super::containers::Signals;
use super::{fill, placeheld, places, read};
use crate::common::{TempDir, num, obj, opt, write_entries};

fn flag_json(f: &PsFlag) -> Value {
    obj([
        ("flag", Value::from(f.flag)),
        ("reason", Value::from(&f.reason)),
        (
            "command",
            f.command.as_ref().map_or(Value::Null, Value::from),
        ),
    ])
}

fn checkout_json(c: &PsCheckout) -> Value {
    let text = |t: &Option<squeal_json::JsString>| t.as_ref().map_or(Value::Null, Value::from);
    let mut o = squeal_json::Object::new();
    o.insert("path", Value::from(&c.path));
    o.insert("folder", Value::from(&c.folder));
    o.insert("commit", text(&c.commit));
    o.insert("commonDir", text(&c.common_dir));
    o.insert("pid", opt(c.pid));
    o.insert("createdAt", opt(c.created_at));
    if let Some(daemon) = c.commit_daemon {
        o.insert("kind", "commit");
        o.insert("daemon", daemon);
    }
    o.insert("owner", c.owner.text());
    o.insert(
        "flags",
        Value::Array(c.flags.iter().map(flag_json).collect()),
    );
    Value::Object(o)
}

/// The home's cache folder on this platform (`cacheHome`, `location.ts`).
pub const HOME_CACHE: &str = if cfg!(target_os = "macos") {
    "Library/Caches"
} else {
    ".cache"
};

/// `value` with `home/$CACHE` as this platform's home cache folder, or back.
pub fn home_cache(value: &Value, from: &str, to: &str) -> Value {
    let text =
        squeal_json::to_string(value).replace(&format!("home/{from}"), &format!("home/{to}"));
    squeal_json::parse(&text).expect("a JSON value")
}

/// Whether the file system folded a name of `tree` into another, as macOS's folds canonically
/// equivalent ones: a folder the tree names that its parent's listing lacks.
fn folds(base: &Path, tree: &[Value]) -> bool {
    tree.iter()
        .filter(|e| read::text(read::field(e, "type", "input.tree[]"), "type") == "dir")
        .any(|e| {
            let path = base.join(read::text(read::field(e, "path", "input.tree[]"), "path"));
            let name = path.file_name().unwrap().to_owned();
            // A folder its mode closes cannot be listed; such names are ASCII.
            fs::read_dir(path.parent().unwrap())
                .is_ok_and(|mut names| !names.any(|d| d.unwrap().file_name() == name))
        })
}

/// `localeCompare` over the case's folders: the rank of each in `collation`, groups of paths
/// that compare equal, in order. A path it does not hold fails.
fn collation(groups: &Value) -> HashMap<String, usize> {
    let mut ranks = HashMap::new();
    for (rank, group) in read::list(groups, "input.collation").iter().enumerate() {
        let at = format!("input.collation[{rank}]");
        for path in read::texts(group, &at) {
            assert!(
                ranks.insert(path.clone(), rank).is_none(),
                "{at}: {path} twice"
            );
        }
    }
    ranks
}

/// The output of a `checkouts` case; `None` when the file system cannot hold its fixture.
pub fn case(kind: &str, line: &Value) -> Option<Value> {
    assert_eq!(kind, "checkouts", "kind");
    let dir = TempDir::new("checkouts");
    let base = dir.path().to_owned();
    let uid = {
        use std::os::unix::fs::MetadataExt;
        f64::from(fs::metadata(&base).unwrap().uid())
    };
    let input = home_cache(
        &fill(read::field(line, "input", "line"), &base, uid),
        "$CACHE",
        HOME_CACHE,
    );
    let tree = read::list(read::field(&input, "tree", "input"), "input.tree");
    write_entries(&base, read::field(&input, "tree", "input"), "input.tree");
    if folds(&base, tree) {
        // Linux file systems keep every name; only there must each case run.
        if cfg!(target_os = "linux") {
            panic!("the temp dir's file system folds names");
        }
        return None;
    }
    let places = places(read::field(&input, "places", "input"), uid);
    let repo = match input.get("repo") {
        Some(Value::Bool(b)) => *b,
        other => panic!("input.repo: not a boolean: {other:?}"),
    };
    let xdg = match input.get("xdgCacheHome") {
        Some(Value::Null) => None,
        Some(Value::String(s)) => Some(
            s.as_str()
                .expect("input.xdgCacheHome: well-formed")
                .to_owned(),
        ),
        other => panic!("input.xdgCacheHome: not text or null: {other:?}"),
    };
    let signals = Signals::of(read::field(&input, "signals", "input"), "input.signals");
    let namespace = read::text(
        read::field(&input, "pidNamespace", "input"),
        "input.pidNamespace",
    );
    let ranks = collation(read::field(&input, "collation", "input"));
    let rank = |path: &str| -> usize {
        *ranks
            .get(path)
            .unwrap_or_else(|| panic!("input.collation: no rank for {path}"))
    };
    let compare = |a: &str, b: &str| rank(a).cmp(&rank(b));
    let send = |pid: i32| signals.send(pid);
    let no_stat = |pid: f64| -> Result<Option<ProcStat>, ()> {
        panic!("a stat read of {pid}: no lease names this namespace")
    };
    let no_home = || -> String { panic!("os.homedir(): places.home is set") };
    let reads = CheckoutReads {
        xdg_cache_home: xdg.as_deref(),
        home_dir: &no_home,
        host: LeaseHost {
            namespace: Some(&namespace),
            stat: &no_stat,
            signal: &send,
        },
        compare: &compare,
    };
    let result = match read_checkouts(&places, repo, &reads) {
        Ok(checkouts) => (
            "checkouts",
            Value::Array(checkouts.iter().map(checkout_json).collect()),
        ),
        Err(message) => ("error", Value::from(message)),
    };
    let mut sent = signals.sent.borrow().clone();
    sent.sort_by(f64::total_cmp);
    let output = obj([
        result,
        (
            "signalled",
            Value::Array(sent.into_iter().map(num).collect()),
        ),
    ]);
    Some(home_cache(
        &placeheld(&output, &base, uid, &["repo/.git".to_owned()]),
        HOME_CACHE,
        "$CACHE",
    ))
}
