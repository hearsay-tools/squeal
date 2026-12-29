//! 032-1163: no answer to a reader query is not an empty answer.
use super::{
    Repo,
    boundary::spawn_via,
    pace::finish,
    relay::{CHECKPOINT, Instead, REFRESH, Relay},
};
use squeal_daemon::socket::Refusal;
use squeal_json::Value;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

const INPUT: &str = "data.txt";
const TEST: &str = "x.test.mjs";

// Keep the daemon in its comparison with disk, while the socket still serves.
struct Gate(PathBuf);
impl Drop for Gate {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn reader() -> Repo {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
            "inputs":{"x.*.mjs":["*.txt"]},"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(r.root.join(INPUT), "old").unwrap();
    fs::write(r.root.join("other.md"), "not read").unwrap();
    r
}

fn partial(r: &Repo, relay: &Relay, names: &[&str]) -> (Value, String) {
    let (code, v, text) = finish(spawn_via(r, relay, names).0);
    let sel = &v["selection"];
    assert_eq!(code, Some(3), "{names:?} {text} {sel}");
    assert_eq!(sel["reason"], "unsynced", "{text} {sel}");
    assert_eq!(sel["result"], "none");
    assert!(text.contains("--wait"), "{text}");
    (sel.clone(), text)
}

#[test]
fn a_busy_engine_leaves_declared_readers_visible_but_cannot_confirm_an_edit() {
    let r = reader();
    let git = r.home.join("bin/git");
    fs::create_dir_all(git.parent().unwrap()).unwrap();
    fs::write(
        &git,
        r#"#!/bin/sh
if [ -e "$0.busy" ] && [ "$(cat "$0.busy")" = "$PPID" ]; then
    : > "$0.held"
    while [ -e "$0.busy" ]; do /bin/sleep 0.02; done
fi
exec /usr/bin/git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let mut daemon = r.start();
    r.status(&["--wait=20000", TEST], 0);
    // The last shared closure belongs to another checkout. The import walk
    // at this checkout's key does not contain a declared, non-imported input.
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.execute(
        "UPDATE test_files SET updated_by='sibling', closure_paths='[]'",
        [],
    )
    .unwrap();
    let gate = Gate(git.with_extension("busy"));
    fs::write(&gate.0, daemon.id().to_string()).unwrap();
    fs::write(r.root.join(INPUT), "just edited").unwrap();
    let relay = Relay::new(&r, |_| false);
    let (source, text) = partial(&r, &relay, &[INPUT]);
    assert!(git.with_extension("held").exists(), "{}", relay.timeline());
    eprintln!("busy: {}", relay.timeline());
    assert!(relay.calls().iter().any(|c| c.tag == REFRESH));
    assert_eq!(source["paths"][0]["kind"], "source", "{text} {source}");
    assert_eq!(source["paths"][0]["selects"], 1);
    assert_eq!(source["testFiles"][0]["path"], TEST);
    assert_eq!(source["complete"].as_bool(), Some(false));
    assert!(
        text.contains("at least 1 test file that reads it"),
        "{text}"
    );
    let (test, _) = partial(&r, &relay, &[TEST]);
    assert_eq!(test["complete"].as_bool(), Some(true));
    assert_eq!(test["paths"][0]["kind"], "test-file");
    for (i, names) in [[INPUT, TEST], [TEST, INPUT]].iter().enumerate() {
        let (both, _) = partial(&r, &relay, names);
        assert_eq!(both["paths"][i], source["paths"][0]);
        assert_eq!(both["paths"][1 - i], test["paths"][0]);
        assert_eq!(both["testFiles"], source["testFiles"]);
        assert_eq!(both["complete"].as_bool(), Some(false));
        assert!(both["unmatched"].as_array().unwrap().is_empty());
    }
    drop(gate);
    r.status(&["--wait=20000", INPUT], 0);
    r.stop();
    daemon.wait().unwrap();
}

#[test]
fn only_an_answered_empty_query_is_unmatched() {
    let r = reader();
    r.run(&["warmup"], 0);
    // The other checkpoints answer. A stored pass must not settle this cut.
    let relay = Relay::replying(&r, |c, _| {
        (c.tag == CHECKPOINT && c.body.contains("other.md"))
            .then_some(Instead::Refuse(Refusal::Busy))
    });
    let (sel, text) = partial(&r, &relay, &[TEST, "other.md"]);
    assert_eq!(sel["paths"][1]["kind"], "pending-discovery", "{sel}");
    assert_eq!(sel["complete"].as_bool(), Some(false));
    assert!(sel["unmatched"].as_array().unwrap().is_empty());
    assert!(
        text.contains("read other.md are not known yet") && !text.contains("closure holds"),
        "{text}"
    );
    let (alone, _) = partial(&r, &relay, &["other.md"]);
    assert_eq!(alone["paths"][0], sel["paths"][1]);
    let v = r.status(&[TEST, "other.md"], 3);
    assert_eq!(v["selection"]["paths"][1]["kind"], "unmatched");
    assert_eq!(v["selection"]["unmatched"][0], "other.md");
}

#[test]
fn a_listed_test_needs_no_reader_checkpoint_beside_a_source() {
    let r = reader();
    r.run(&["warmup"], 0);
    for names in [&[TEST][..], &[TEST, INPUT], &[INPUT, TEST]] {
        let relay = Relay::new(&r, |_| false);
        let (code, v, text) = finish(spawn_via(&r, &relay, names).0);
        let why = relay.timeline();
        eprintln!("{names:?}: {why}");
        assert_eq!(code, Some(0), "{names:?} {text} {v} {why}");
        let calls = relay.calls();
        let readers = calls
            .iter()
            .filter(|c| c.tag == CHECKPOINT && !c.plain_checkpoint())
            .collect::<Vec<_>>();
        assert_eq!(readers.len(), names.len() - 1, "{why}");
        assert!(readers.iter().all(|c| c.body.contains(INPUT)), "{why}");
    }
}
