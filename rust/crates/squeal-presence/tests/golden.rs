//! Row 032-12: `test/contracts/presence/presence.jsonl`, generated from TypeScript's presence
//! and identity readers, reproduced line by line. Each daemon case is rebuilt on disk: the store
//! from `schema.sql` with the case's rows, the marks beside the lock with the start mark's
//! mtime, the lock database free or held by this process, and the processes a start mark names
//! supplied through [`Probes`]. The lock probe itself is the real one, counted.

mod common;

use std::cell::Cell;
use std::fs::{self, File};
use std::time::{Duration, UNIX_EPOCH};

use common::{Fake, TempDir, contract, lock, make_store, suffixed, write_mark};
use squeal_json::{Object, Value};
use squeal_presence::{
    DaemonView, Down, Life, RevisionCommit, daemon_view, live_daemon_version, lock_file_for,
    read_git_head, status_identity,
};
use squeal_store::StoreKind;
use squeal_store::repos::{Revision, Trigger, worktree};

fn text<'v>(v: &'v Value, key: &str) -> &'v str {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("{key}: {:?}", v[key]))
}

fn f64_of(v: &Value) -> f64 {
    match v {
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        other => panic!("not a number: {other:?}"),
    }
}

fn daemon_case(input: &Value) -> Value {
    let dir = TempDir::new("daemon");
    let fixture = dir.path();
    let common_dir = fixture.join("worktree").join(".git");
    fs::create_dir_all(&common_dir).unwrap();
    fs::write(common_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let root = fixture.join(text(input, "root"));
    fs::create_dir_all(&root).unwrap();
    let rows = input["rows"].as_array().unwrap();
    let store = common_dir.join("squeal").join("store.sqlite");
    make_store(&store, rows, fixture);
    let id = text(input, "worktreeId");
    let now = f64_of(&input["now"]);

    let row_common_dir = rows
        .iter()
        .find(|r| r["table"].as_str() == Some("worktrees"))
        .map(|r| {
            r["row"]["common_dir"]["text"]
                .as_str()
                .unwrap()
                .replace("$FIXTURE", &fixture.to_string_lossy())
        });
    let lock_file = lock_file_for(
        row_common_dir
            .as_deref()
            .unwrap_or(&common_dir.to_string_lossy()),
        id,
    );
    let marks = &input["marks"];
    if let Some(start) = marks["starting"].as_str() {
        let path = suffixed(&lock_file, ".starting");
        write_mark(path.clone(), start);
        let ms = f64_of(&marks["startingMtimeMs"]);
        let at = UNIX_EPOCH + Duration::from_millis(ms as u64);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }
    for (key, suffix) in [("spawned", ".spawned"), ("stopped", ".stopped")] {
        if let Some(mark) = marks[key].as_str() {
            write_mark(suffixed(&lock_file, suffix), mark);
        }
    }
    let processes = input["processes"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(pid, p)| {
            let state = text(p, "state");
            let flags = f64_of(&p["flags"]) as i64;
            let zombie = state == "Z" || state == "X";
            let life = Life {
                start: f64_of(&p["start"]),
                dying: zombie || flags & 4 != 0,
                zombie,
                stopped: state == "T" || state == "t",
            };
            (pid.as_str().unwrap().parse().unwrap(), life)
        })
        .collect();
    let probes = Fake {
        processes,
        probed: Cell::new(false),
    };
    let held = lock(&lock_file, text(input, "lock"));
    let root_common_dir = squeal_store::layout::resolve_common_dir(&root).unwrap();
    let (view, version) = squeal_store::read(&store, StoreKind::Main, |s| {
        let row = worktree(s, id)?;
        let view = daemon_view(
            s,
            id,
            now,
            row.as_ref(),
            root_common_dir.as_deref(),
            &probes,
        )?;
        let version = live_daemon_version(row.as_ref(), &view).map(str::to_owned);
        Ok((view, version))
    })
    .unwrap();
    drop(held);
    let mut out = Object::new();
    out.insert("daemon", view.to_json());
    out.insert("liveDaemonVersion", version);
    out.insert("lockProbed", probes.probed.get());
    Value::Object(out)
}

/// Writes `files` (a `null` text is a directory) under a new directory.
fn git_files(files: &Value) -> TempDir {
    let dir = TempDir::new("git");
    for (path, text) in files.as_object().unwrap().iter() {
        let full = dir.path().join(path.as_str().unwrap());
        match text.as_str() {
            None => fs::create_dir_all(&full).unwrap(),
            Some(text) => {
                fs::create_dir_all(full.parent().unwrap()).unwrap();
                fs::write(&full, text).unwrap();
            }
        }
    }
    dir
}

fn git_head_case(input: &Value) -> Value {
    let dir = git_files(&input["files"]);
    let head = read_git_head(&dir.path().join(text(input, "root"))).unwrap();
    Value::from(head)
}

fn identity_case(input: &Value) -> Value {
    let dir = git_files(&input["files"]);
    let latest = match &input["latest"] {
        Value::Null => None,
        l => Some(Revision {
            worktree_id: "w".into(),
            number: l["number"].as_i64().unwrap(),
            created_at: 0,
            head: l["head"].as_str().map(str::to_owned),
            dirty: l["dirty"].as_bool().unwrap(),
            trigger: Trigger::Watch,
            changes: Value::Array(vec![]),
        }),
    };
    let commit = match &input["commit"] {
        Value::Null => None,
        c => Some(RevisionCommit {
            head: c["head"].as_str().map(str::to_owned),
            since_head: c["sinceHead"].as_i64().unwrap(),
            dirty: c["dirty"].as_bool().unwrap(),
        }),
    };
    let daemon = match text(input, "daemon") {
        "alive" => DaemonView::Alive {
            last_heartbeat_at: 1,
            stopping: None,
            short: None,
            late: None,
        },
        _ => DaemonView::Down(Down::default()),
    };
    let root = dir.path().join(text(input, "root"));
    status_identity(&root, latest.as_ref(), commit.as_ref(), &daemon)
        .unwrap()
        .to_json()
}

#[test]
fn reproduces_every_golden_line() {
    let file = contract("presence/presence.jsonl");
    let mut lines = file.lines();
    let header = squeal_json::parse(lines.next().expect("a header")).unwrap();
    let constants = &header["constants"];
    let pinned = [
        (
            "HEARTBEAT_GRACE_INTERVALS",
            squeal_presence::HEARTBEAT_GRACE_INTERVALS as f64,
        ),
        (
            "DAEMON_START_GRACE_MS",
            squeal_presence::DAEMON_START_GRACE_MS,
        ),
        (
            "DAEMON_START_SLOW_MS",
            squeal_presence::DAEMON_START_SLOW_MS,
        ),
        ("HANDOFF_BOUND_MS", squeal_presence::HANDOFF_BOUND_MS),
        ("FEED_LATE_MS", squeal_presence::FEED_LATE_MS),
        (
            "MAX_PERSISTED_NOTES",
            squeal_presence::MAX_PERSISTED_NOTES as f64,
        ),
    ];
    for (name, value) in pinned {
        assert_eq!(f64_of(&constants[name]), value, "constant {name}");
    }
    assert_eq!(
        constants.as_object().unwrap().len(),
        pinned.len(),
        "an unknown constant"
    );
    let mut failures = Vec::new();
    let mut count = 0;
    for line in lines {
        let case = squeal_json::parse(line).unwrap();
        let (kind, name) = (text(&case, "kind"), text(&case, "name"));
        let got = match kind {
            "daemon" => daemon_case(&case["input"]),
            "gitHead" => git_head_case(&case["input"]),
            "identity" => identity_case(&case["input"]),
            other => panic!("unknown kind {other} ({name})"),
        };
        let (got, want) = (
            squeal_json::to_string(&got),
            squeal_json::to_string(&case["output"]),
        );
        if got != want {
            failures.push(format!("{kind} {name}:\n  want {want}\n  got  {got}"));
        }
        count += 1;
    }
    assert!(count > 100, "only {count} cases");
    assert!(
        failures.is_empty(),
        "{} of {count} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
