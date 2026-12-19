use super::*;
use std::fs;

#[track_caller]
fn until(mut check: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(12);
    while !check() {
        assert!(Instant::now() < end, "condition never reached");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn departed_claim_goes_back_to_the_worktree_still_at_the_old_key() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put(
        "x.test.mjs",
        r#"import test from 'node:test'; import fs from 'node:fs';
        test('broken', async () => {
          if (fs.existsSync('../delay')) {
            fs.writeFileSync('../started', '');
            await new Promise(resolve => setTimeout(resolve,3000));
          }
          throw Error('ouch');
        });"#,
    );
    for args in [
        vec![
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qam",
            "failing",
        ],
        vec!["worktree", "add", "-q", "--detach", "../b"],
    ] {
        assert!(r.cmd("git").args(args).status().unwrap().success());
    }
    fs::create_dir(r.root.join("../b/node_modules")).unwrap();
    r.cli(&["run", "tests", "--wait", "10000"], 1);
    r.put("../delay", "");
    r.cli(&["retry", "x.test.mjs", "--reason", "environment"], 0);
    until(|| r.root.join("../started").exists());
    let record = || {
        let raw: String = r
            .db()
            .query_row("SELECT value FROM meta WHERE key='retries'", [], |row| {
                row.get(0)
            })
            .unwrap();
        squeal_json::parse(&raw).unwrap()[0].clone()
    };
    let first = record();
    let owner = first["claim"]["worktreeId"].as_str().unwrap();
    r.put(
        "x.test.mjs",
        "import test from 'node:test'; test('pass',()=>{});",
    );
    r.cli(&["status", "--wait", "10000", "x.test.mjs"], 0);
    fs::remove_file(r.root.join("../delay")).unwrap();
    let b = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .current_dir(r.root.join("../b"))
        .arg("start")
        .output()
        .unwrap();
    assert!(b.status.success(), "{b:?}");
    until(|| !record()["end"].is_null());
    let end = &record()["end"];
    assert_eq!(end["outcome"], "failed");
    assert_ne!(end["worktreeId"], owner);
    let db = r.db();
    let (runs, id, key): (i64, String, String) = db
        .query_row(
            "SELECT count(*), r.id, k.key FROM runs r JOIN test_file_keys k USING(worktree_id)
             WHERE r.worktree_id=? AND r.end_state='completed'",
            [end["worktreeId"].as_str().unwrap()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(runs, 1);
    assert_eq!(end["runId"], id.as_str());
    assert_eq!(first["key"], key.as_str());
    let current: String = db
        .query_row(
            "SELECT key FROM test_file_keys WHERE worktree_id=?",
            [owner],
            |r| r.get(0),
        )
        .unwrap();
    assert_ne!(current, key);
}

#[test]
fn slow_wait_returns_news_not_a_failure_verdict() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put("z.test.mjs", FAIL);
    let slow = r.cli(&["run", "--slow", "--wait", "10000"], 0);
    assert!(slow.contains("1 known failure"), "{slow}");
    let ordinary = r.cli(&["run", "slow", "--wait", "10000"], 1);
    assert!(ordinary.contains("1 known failure"), "{ordinary}");
    r.cli(&["run", "--slow", "--wait=0"], 3);
}

fn large_inventory(dir: &str, extra: usize) {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    fs::create_dir_all(r.root.join(dir)).unwrap();
    for i in 0..extra {
        r.put(&format!("{dir}/{i}.test.mjs"), FAIL);
    }
    let text = r.cli(&["run", "tests", "x.test.mjs", "--wait", "60000"], 0);
    assert!(text.contains("these paths select 1 test file"), "{text}");
    let counts: (i64, i64) = r
        .db()
        .query_row(
            "SELECT count(*), (SELECT count(*) FROM runs) FROM test_file_keys",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (extra as i64 + 1, 1));
}
#[test]
fn one_path_beyond_projection_count() {
    large_inventory("a", 2048);
}
#[test]
fn one_path_beyond_projection_bytes() {
    large_inventory(&vec!["a".repeat(180); 4].join("/"), 1500);
}

#[test]
fn live_report_does_not_suggest_starting_its_daemon() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put("x.test.mjs", FAIL);
    r.put("z.test.mjs", FAIL);
    let text = r.cli(&["run", "tests", "--wait", "10000"], 1);
    assert!(
        !text.contains("no daemon has validated") && !text.contains("squeal start"),
        "{text}"
    );
}
