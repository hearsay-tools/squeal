use super::*;
use std::time::{Duration, Instant};

fn until(mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !ready() {
        assert!(Instant::now() < end, "fixture never ready");
        std::thread::sleep(Duration::from_millis(40));
    }
}

#[test]
fn background_completion_survives_stop_without_join() {
    for ts in [false, true] {
        let r = Repo::pair(PASS, FAIL);
        let _stop = Cleanup(&r, ts);
        r.output(ts, &["start"], 0);
        let args = ["status", "--at=HEAD~1", "a.test.mjs"];
        let ask = r.json(ts, &[&args[..], &["--run", "--wait=0"]].concat(), 3);
        // Observe persistence without letting a comparison certify the result.
        let db = rusqlite::Connection::open_with_flags(
            r.0.path().join("repo/.git/squeal/store.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        until(|| {
            db.query_row(
                "SELECT count(DISTINCT worktree_id) FROM results",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
                == 2
        });
        drop(db);
        if !ts {
            let tree = Path::new(ask["run"]["commit"]["tree"].as_str().unwrap());
            until(|| tree.parent().unwrap().with_extension("proven").is_file());
        }
        r.output(ts, &["stop", "--at", "HEAD~1"], 0);
        for flags in [&["--wait"][..], &[], &["--run", "--wait=15000"]] {
            if flags.is_empty() {
                r.output(ts, &["stop"], 0);
            }
            if flags.contains(&"--run") {
                r.output(ts, &["start"], 0);
            }
            let v = r.json(ts, &[&args[..], flags].concat(), 0);
            assert_eq!(v["counts"]["pass -> fail"], 1, "{v:?}");
        }
    }
}

#[test]
fn rejected_pass_cannot_cross_commits() {
    struct Base<'a>(&'a Repo);
    impl Drop for Base<'_> {
        fn drop(&mut self) {
            self.0.cli(false, &["stop", "--at", "HEAD~2"]);
        }
    }
    const GATED: &str = r#"import test from 'node:test';
import {existsSync, readFileSync, writeFileSync} from 'node:fs';
test('works', async () => {
    const dir = process.env.HOME + '/';
    writeFileSync(dir+'ready', process.cwd());
    for(let i=0; i<500 && !existsSync(dir+'gate'); i++) await new Promise(r=>setTimeout(r,50));
    const value = readFileSync('unused.txt','utf8');
    writeFileSync(dir+'seen', value);
    await new Promise(r=>setTimeout(r,300));
    if(value !== 'BAD') throw Error(value);
})"#;
    for contaminate in [false, true] {
        let r = Repo::pair(PASS, FAIL);
        r.put("a.test.mjs", GATED);
        r.put("unused.txt", "unused");
        r.git(&["commit", "-qam", "gated"]);
        r.put("unrelated.txt", "unrelated");
        r.git(&["add", "unrelated.txt"]);
        r.git(&["commit", "-qm", "unrelated"]);
        r.put("a.test.mjs", FAIL);
        r.git(&["commit", "-qam", "fail"]);
        let _stop = Cleanup(&r, false);
        let _base = Base(&r);
        let home = r.0.path().join("home");
        let open = || fs::write(home.join("gate"), "").unwrap();
        let seen = || fs::read_to_string(home.join("seen")).unwrap_or_default();
        r.output(false, &["start"], 0);
        if contaminate {
            std::thread::scope(|s| {
                let child = s.spawn(|| {
                    r.json(
                        false,
                        &[
                            "status",
                            "--at=HEAD~1",
                            "a.test.mjs",
                            "--run",
                            "--wait=15000",
                        ],
                        3,
                    )
                });
                let ready = || fs::read_to_string(home.join("ready")).unwrap_or_default();
                until(|| !ready().is_empty());
                let file = Path::new(&ready()).join("unused.txt");
                assert!(file.starts_with(r.0.path()));
                fs::write(&file, "BAD").unwrap();
                open();
                until(|| seen() == "BAD");
                fs::write(file, "unused").unwrap();
                let v = child.join().unwrap();
                assert_eq!(v["files"][0]["at"]["state"], "not comparable", "{v:?}");
            });
            r.output(false, &["stop", "--at", "HEAD~1"], 0);
            r.json(false, &["status", "--at=HEAD~1", "a.test.mjs", "--wait"], 3);
        } else {
            open();
        }
        let read = |flags: &[&str]| {
            let args = ["status", "--at=HEAD~2", "a.test.mjs"];
            let v = r.json(false, &[&args[..], flags].concat(), 0);
            assert_eq!(v["files"][0]["at"]["state"], "fail", "{v:?}");
            assert_eq!(v["files"][0]["now"]["state"], "fail", "{v:?}");
            assert_eq!(v["counts"]["unchanged"], 1, "{v:?}");
            v
        };
        let first = read(&["--run", "--wait=15000"]);
        assert_eq!(first["run"]["commit"]["files"], 1, "{first:?}");
        assert_eq!(seen(), "unused");
        read(&["--wait"]);
        r.output(false, &["stop", "--at", "HEAD~2"], 0);
        read(&["--wait"]);
        r.output(false, &["stop"], 0);
        read(&[]);
    }
}

#[test]
fn a_different_run_at_the_same_key_needs_its_own_proof() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    let args = [
        "status",
        "--at=HEAD~1",
        "a.test.mjs",
        "--run",
        "--wait=15000",
    ];
    let result = r.json(false, &args, 0);
    let tree = Path::new(result["run"]["commit"]["tree"].as_str().unwrap());
    let proof = tree.parent().unwrap().with_extension("proven");
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    let old = fs::read_to_string(&proof).unwrap();
    let mismatched = regex::Regex::new(r#""startedAt":\d+"#)
        .unwrap()
        .replace(&old, r#""startedAt":1"#);
    assert_ne!(old, mismatched);
    fs::write(proof, mismatched.as_bytes()).unwrap();
    r.json(false, &args[..3], 3);
    r.json(false, &["status", "--at=HEAD~1", "a.test.mjs", "--wait"], 3);
    let v = r.json(false, &args, 0);
    assert_eq!(v["run"]["commit"]["files"], 1, "{v:?}");
    assert_eq!(v["counts"]["pass -> fail"], 1, "{v:?}");
}
