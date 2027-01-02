//! 032-1446: a plain question beside a test that runs for long.
use super::Repo;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    thread,
    time::{Duration, Instant},
};

/// Git for the daemon. What only a new list of the worktree asks takes longer
/// than a question has, as it does in a big project.
const GIT: &str = r#"#!/bin/sh
case "$*" in "config -z --get-regexp"*)
    echo list >> "$0.lists"
    [ -e "$0.slow" ] && /bin/sleep 0.9;;
esac
exec /usr/bin/git "$@"
"#;

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn every_question_beside_a_run_is_answered_in_its_time() {
    let r = Repo::new();
    let git = r.home.join("bin/git");
    fs::create_dir_all(git.parent().unwrap()).unwrap();
    fs::write(&git, GIT).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let lists = || fs::read_to_string(git.with_extension("lists")).map_or(0, |s| s.lines().count());
    let mut daemon = r.start();
    r.status(&["--wait=20000", "x.test.mjs"], 0);
    let gate = r.home.join("gate");
    let held = gate.with_extension("held");
    fs::write(&gate, "").unwrap();
    let long = format!(
        "import test from 'node:test';import fs from 'node:fs';
test('long',async()=>{{fs.writeFileSync({held:?},'');
while(fs.existsSync({gate:?}))await new Promise(r=>setTimeout(r,20));}});"
    );
    fs::write(r.root.join("long.test.mjs"), long).unwrap();
    until("the long test runs", || held.exists());
    // No test reads it, but the daemon looks, and its list is a new one.
    let before = lists();
    fs::write(r.root.join("notes.txt"), "nobody reads this").unwrap();
    until("a look", || lists() > before);
    thread::sleep(Duration::from_millis(500));
    fs::write(git.with_extension("slow"), "").unwrap();
    let before = lists();
    for question in 0..4 {
        let told = r.status(&["x.test.mjs"], 0);
        let selection = &told["selection"];
        assert_eq!(selection["result"], "pass", "{question} {selection}");
    }
    assert_eq!(lists(), before, "a question began a new list");
    fs::remove_file(git.with_extension("slow")).unwrap();
    fs::remove_file(&gate).unwrap();
    r.status(&["--wait=20000", "long.test.mjs"], 0);
    r.stop();
    daemon.wait().unwrap();
}
