//! 032-1331: a take that did not succeed is neither a take that is paid for nor
//! one that is done. Another writer changes what was observed, as runs do, until
//! the reader gave up its plan three times.
use super::{
    again::{FILES, SLOW, many_of, publish, reads},
    *,
};
use std::sync::atomic::{AtomicBool, Ordering};

const LOOK: &str = r#","lookAgain":{"everySeconds":2,"forSeconds":60}"#;

/// Its clone's `git fetch` waits for `go`, and `merge-base` fails while `broken`
/// exists. A take costs so much that its rest would be longer than `LOOK`.
fn held_up(r: &Repo) {
    use std::os::unix::fs::PermissionsExt;
    let dir = r.home.join("bin");
    fs::create_dir(&dir).unwrap();
    let script = r#"#!/bin/sh
case "$1" in
 fetch) echo fetch >> "$HOME/calls"; while ! test -e "$HOME/go"; do sleep 0.05; done;;
 ls-tree) sleep 0.3;;
 merge-base) ! test -e "$HOME/broken" || { echo broken >> "$HOME/calls"; exit 1; };;
esac
exec /usr/bin/git "$@"
"#;
    fs::write(dir.join("git"), script).unwrap();
    fs::set_permissions(dir.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
}
/// One test loads what no import names, so the export has something observed.
fn one_reads(i: usize) -> String {
    if i == FILES - 1 {
        reads(i)
    } else {
        TEST.into()
    }
}
/// The export is taken: each file is compared, and the others have its result.
#[track_caller]
fn comes(r: &Repo, exports: i64) {
    let current = || r.status(&[], 0)["testFileCounts"]["current"].as_i64();
    until(|| current() >= Some(FILES as i64) && r.count(IMPORTS) == exports);
}
fn refusals(r: &Repo) -> i64 {
    r.count(
        "SELECT coalesce(sum(length(value)-length(replace(value,'will try again','will try agai'))),0)
         FROM meta WHERE key LIKE 'notes.%'",
    )
}
/// While `then` and until the reader was refused that often more. False if a
/// take came through: its plan can be made and written between two commits.
#[must_use]
fn refuse(r: &Repo, times: i64, then: impl FnOnce()) -> bool {
    let imports = || r.count(IMPORTS);
    let (before, taken) = (refusals(r), imports());
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let db = r.store();
            let wait = |ms| db.busy_timeout(Duration::from_millis(ms)).unwrap();
            db.execute_batch("PRAGMA synchronous=OFF").unwrap();
            while !done.load(Ordering::Relaxed) {
                wait(0);
                if db.execute_batch("BEGIN IMMEDIATE").is_ok() {
                    wait(5000);
                    let sql = "INSERT INTO meta(key,value) VALUES('observed.app','{}')
                               ON CONFLICT(key) DO UPDATE SET value=value||' '";
                    db.execute(sql, []).unwrap();
                    std::thread::sleep(Duration::from_millis(1));
                    db.execute_batch("COMMIT").unwrap();
                }
                std::thread::sleep(Duration::from_micros(100));
            }
        });
        then();
        let end = Instant::now() + Duration::from_secs(40);
        while refusals(r) < before + times && imports() == taken && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        done.store(true, Ordering::Relaxed);
    });
    refusals(r) >= before + times && imports() == taken
}
/// A clone whose first take was refused that often, with no take since.
fn first_refused(times: i64) -> (Repo, Repo, std::process::Child) {
    for _ in 0..5 {
        let (from, file, r) = many_of(LOOK, one_reads);
        publish(&from, &file);
        held_up(&r);
        let child = r.start();
        until(|| calls(&r).contains("fetch"));
        if refuse(&r, times, || fs::write(r.home.join("go"), "").unwrap()) {
            return (from, r, child);
        }
        ends(&r, child);
    }
    panic!("never refused");
}
const IMPORTS: &str = "SELECT count(*) FROM imports";
fn ends(r: &Repo, mut child: std::process::Child) {
    r.stop();
    assert!(child.wait().unwrap().success());
}
fn kept(r: &Repo) -> PathBuf {
    let mut all = fs::read_dir(r.root.join(".git/squeal/exports")).unwrap();
    let one = all.next().unwrap().unwrap().path();
    assert!(all.next().is_none());
    one
}

#[test]
fn a_first_take_that_is_refused_once_comes() {
    let (_from, r, child) = first_refused(1);
    comes(&r, 1);
    assert_eq!(r.count(RUNS), 0);
    assert_eq!(calls(&r), "fetch\n");
    ends(&r, child);
}

#[test]
fn a_first_take_that_is_refused_again_and_again_comes() {
    let (_from, r, child) = first_refused(3);
    comes(&r, 1);
    assert_eq!(r.count(RUNS), 0);
    ends(&r, child);
}

#[test]
fn a_refused_take_whose_export_is_gone_or_damaged_comes() {
    for damage in [false, true] {
        let (_from, r, child) = first_refused(1);
        let file = kept(&r);
        fs::remove_file(&file).unwrap();
        if damage {
            fs::write(file, "no export").unwrap();
        }
        comes(&r, 1);
        assert_eq!(r.count(RUNS), 0);
        assert_eq!(calls(&r), "fetch\nfetch\n");
        ends(&r, child);
    }
}

#[test]
fn a_refused_take_comes_when_git_answers_again() {
    let (_from, r, child) = first_refused(1);
    fs::write(r.home.join("broken"), "").unwrap();
    until(|| calls(&r).contains("broken"));
    fs::remove_file(r.home.join("broken")).unwrap();
    comes(&r, 1);
    assert_eq!(r.count(RUNS), 0);
    ends(&r, child);
}

#[test]
fn the_take_of_the_next_export_comes_after_refusals() {
    let (from, file, r) = many_of(LOOK, one_reads);
    publish(&from, &file);
    held_up(&r);
    fs::write(r.home.join("go"), "").unwrap();
    fs::write(r.home.join("slow"), "").unwrap();
    let child = r.start();
    comes(&r, 1);
    let mut refused = false;
    for exports in 2..7 {
        // Its take adds what a new test observed. A run here would add the same,
        // so that takes longer.
        let new = format!("new-{exports}.test.mjs");
        fs::write(from.root.join(new), format!("{}{SLOW}", reads(0))).unwrap();
        from.git(&["add", "."]);
        from.git(&["commit", "-qm", "next"]);
        let mut there = from.start();
        from.run(&["run", "--all", "--wait"], 0);
        from.stop();
        assert!(there.wait().unwrap().success());
        from.run(&["export", "--out", file.to_str().unwrap()], 0);
        from.git(&["push", "-q", "origin", "HEAD"]);
        publish(&from, &file);
        refused = refuse(&r, 2, || r.git(&["pull", "-q", "--ff-only"]));
        comes(&r, exports);
        if refused {
            break;
        }
    }
    ends(&r, child);
    assert!(refused, "never refused");
}
