//! `checkouts` cases (`checkouts-cases.ts`): the fixture tree is rebuilt under a temp dir and
//! `read_checkouts` reads it with the case's `XDG_CACHE_HOME`, signal 0 answering by the case's
//! `signals`, and `localeCompare` as code-unit order (the fixture's names order alike in both).
//! The host's PID namespace is one no marker names, so a lease with a namespace is unknown
//! without a stat read.

use std::fs;

use squeal_json::Value;
use squeal_keys::js::compare_utf16;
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

/// The output of a `checkouts` case.
pub fn case(kind: &str, line: &Value) -> Value {
    assert_eq!(kind, "checkouts", "kind");
    let dir = TempDir::new("checkouts");
    let base = dir.path().to_owned();
    let uid = {
        use std::os::unix::fs::MetadataExt;
        f64::from(fs::metadata(&base).unwrap().uid())
    };
    let input = fill(read::field(line, "input", "line"), &base, uid);
    read::list(read::field(&input, "tree", "input"), "input.tree");
    write_entries(&base, read::field(&input, "tree", "input"));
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
    let send = |pid: i32| signals.send(pid);
    let no_stat = |pid: f64| -> Result<Option<ProcStat>, ()> {
        panic!("a stat read of {pid}: no lease names this namespace")
    };
    let no_home = || -> String { panic!("os.homedir(): places.home is set") };
    let reads = CheckoutReads {
        xdg_cache_home: xdg.as_deref(),
        home_dir: &no_home,
        host: LeaseHost {
            namespace: Some("pid:[4026531836]"),
            stat: &no_stat,
            signal: &send,
        },
        compare: &compare_utf16,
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
    placeheld(&output, &base, uid, &["repo/.git".to_owned()])
}
