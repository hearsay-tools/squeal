use super::*;
use std::fs;

#[track_caller]
pub(super) fn until(mut check: impl FnMut() -> bool) {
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
    r.cli(&["run", "tests", "--wait", "30000"], 1);
    // Its new failure is looked at once more (032-904). That run is not the retry's.
    let count = "SELECT count(*) FROM runs WHERE ended_at IS NOT NULL";
    until(|| r.db().query_row(count, [], |row| row.get(0)) == Ok(2));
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

#[test]
fn checkpoint_id_links_forced_runs_and_distinguishes_full_from_fast() {
    use squeal_states::reads::{checkpoint_by_id, last_completed, last_completed_full};
    use squeal_store::{StoreKind, layout::worktree_id_for, read};
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    let worktree = worktree_id_for(&r.root).unwrap();
    let store = r.root.join(".git/squeal/store.sqlite");
    let mut full = None;
    // The full suite and the fast lane have identical counts here.
    for (mode, force) in [
        ("--fast", true),
        ("--all", true),
        ("--fast", false),
        ("--fast", true),
    ] {
        let mut args = vec!["run", mode, "--wait", "10000"];
        if force {
            args.push("--force");
        }
        let text = r.cli(&args, 0);
        assert!(!text.contains("no daemon has validated"), "{text}");
        let id = text.split_whitespace().nth(1).unwrap();
        if mode == "--all" {
            full = Some(id.to_owned());
        }
        let (kind, files, runs): (String, i64, i64) = r
            .db()
            .query_row(
                "SELECT kind,json_array_length(test_files),
              (SELECT count(*) FROM runs WHERE checkpoint_id=c.id AND worktree_id=c.worktree_id)
             FROM checkpoints c WHERE id=? AND end_state='completed' AND completed_at>=started_at",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(kind, "run-all");
        assert_eq!(
            (files, runs),
            (i64::from(force), i64::from(force)),
            "{text}"
        );
        read(&store, StoreKind::Main, |s| {
            let (record, owner) = checkpoint_by_id(s, id)?.unwrap();
            assert_eq!(worktree, owner);
            assert_eq!(record.lane.as_deref(), (mode == "--fast").then_some("fast"));
            assert_eq!(last_completed(s, &owner)?.unwrap().id, id);
            assert_eq!(last_completed_full(s, &owner)?.map(|c| c.id), full);
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn checkpoint_is_durable_before_dispatch_and_finishes_without_a_waiter() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put(
        "x.test.mjs",
        r#"import test from 'node:test'; import fs from 'node:fs';
        test('delayed', async () => {
          fs.writeFileSync('../started', '');
          for (let i=0; i<200 && !fs.existsSync('../done'); i++)
            await new Promise(resolve => setTimeout(resolve,50));
        });"#,
    );
    let text = r.cli(&["run", "--all", "--force"], 0);
    let id = text.split_whitespace().nth(1).unwrap();
    until(|| r.root.join("../started").exists());
    let state = || {
        r.db()
            .query_row("SELECT end_state FROM checkpoints WHERE id=?", [id], |r| {
                r.get::<_, Option<String>>(0)
            })
            .unwrap()
    };
    assert!(state().is_none());
    let joined = r.cli(&["run", "--all", "--force"], 0);
    assert_eq!(joined.split_whitespace().nth(1), Some(id));
    r.put("../done", "");
    until(|| state().as_deref() == Some("completed"));
    let linked: i64 = r
        .db()
        .query_row(
            "SELECT count(*) FROM runs WHERE checkpoint_id=?",
            [id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(linked, 1);
}

#[test]
fn a_changed_input_gives_the_stored_checkpoint_its_result_at_the_new_key() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put("x.test.mjs", r#"import test from 'node:test'; import fs from 'node:fs';
        test('move', () => fs.writeFileSync('x.test.mjs', "import test from 'node:test'; import fs from 'node:fs'; test('changed',()=>fs.writeFileSync('../ran',''));"));"#);
    // Its first run changed its own source, so that run counts for nothing.
    let text = r.cli(&["run", "--all", "--force", "--wait", "10000"], 0);
    let id = text.split_whitespace().nth(1).unwrap();
    let row: (i64, String) = r
        .db()
        .query_row(
            "SELECT revision,end_state FROM checkpoints WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(row, (1, "completed".into()), "{text}");
    assert!(r.root.join("../ran").exists());
}

pub(super) fn gate(r: &Repo, name: &str) {
    r.put(
        &format!("{name}.test.mjs"),
        &r#"import test from 'node:test'; import fs from 'node:fs';
        test('gate', async () => {
          fs.appendFileSync('../started-NAME', '1');
          for (let i=0; i<400 && !fs.existsSync('../done-NAME'); i++)
            await new Promise(resolve => setTimeout(resolve,50));
        });"#
            .replace("NAME", name),
    );
}

#[test]
fn covered_fast_force_finishes_before_slow() {
    covered_fast(true);
}
#[test]
fn covered_fast_cached_finishes_before_slow() {
    covered_fast(false);
}

fn covered_fast(force: bool) {
    use squeal_states::reads::{checkpoint_by_id, last_completed, last_completed_full};
    use squeal_store::{StoreKind, read};
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    gate(&r, "x");
    gate(&r, "z");
    if !force {
        r.put("../done-x", "");
    }
    r.cli(&["start"], 0);
    let text = r.cli(&["run", "--all", "--force"], 0);
    let full = text.split_whitespace().nth(1).unwrap();
    let db = r.db();
    let count = |sql| {
        db.query_row(sql, [full], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    let text = if force {
        until(|| r.root.join("../started-x").exists());
        let child = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(["run", "--fast", "--force", "--wait", "6000"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        until(|| {
            count(
                "SELECT count(*) FROM checkpoints c
                 JOIN meta m ON m.key='checkpoint-lanes.'||c.worktree_id, json_each(m.value) j
                 WHERE j.key=c.id AND j.value='fast' AND c.id!=? AND end_state IS NULL",
            ) == 1
        });
        r.put("../done-x", "");
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    } else {
        until(|| r.root.join("../started-z").exists());
        r.cli(&["run", "--fast", "--wait", "2000"], 0)
    };
    let fast = text.split_whitespace().nth(1).unwrap();
    assert_ne!(full, fast);
    until(|| r.root.join("../started-z").exists());
    let check = |done: bool| {
        assert_eq!(
            fs::read_to_string(r.root.join("../started-x")).unwrap(),
            "1"
        );
        assert_eq!(
            count("SELECT count(*) FROM runs WHERE checkpoint_id=? AND end_state='completed'"),
            if done { 2 } else { 1 }
        );
        read(
            &r.root.join(".git/squeal/store.sqlite"),
            StoreKind::Main,
            |s| {
                let (record, owner) = checkpoint_by_id(s, fast)?.unwrap();
                assert_eq!(record.lane.as_deref(), Some("fast"));
                assert_eq!(
                    last_completed(s, &owner)?.unwrap().id,
                    if done { full } else { fast }
                );
                assert_eq!(
                    last_completed_full(s, &owner)?.map(|c| c.id),
                    done.then(|| full.to_owned())
                );
                Ok(())
            },
        )
        .unwrap();
    };
    let queued: i64 = db.query_row(
        "SELECT json_array_length(test_files) FROM checkpoints WHERE id=? AND end_state='completed'",
        [fast], |r| r.get(0),
    ).unwrap();
    assert_eq!(queued, i64::from(force));
    assert_eq!(
        count("SELECT count(*) FROM checkpoints WHERE id=? AND end_state IS NULL"),
        1
    );
    check(false);
    r.put("../done-z", "");
    until(|| count("SELECT count(*) FROM checkpoints WHERE id=? AND end_state='completed'") == 1);
    check(true);
    assert_eq!(
        db.query_row("SELECT count(*) FROM runs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        fs::read_to_string(r.root.join("../started-z")).unwrap(),
        "1"
    );
}

#[test]
fn plain_fast_child_does_not_block_covered_forced_fast_child() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    gate(&r, "x");
    gate(&r, "z");
    r.cli(&["start"], 0);
    let full_text = r.cli(&["run", "--all", "--force"], 0);
    let full = full_text.split_whitespace().nth(1).unwrap().to_owned();
    until(|| r.root.join("../started-x").exists());
    let plain_text = r.cli(&["run", "--fast"], 0);
    let plain = plain_text.split_whitespace().nth(1).unwrap().to_owned();
    assert_ne!(full, plain);
    let forced = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["run", "--fast", "--force", "--wait", "6000"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let db = r.db();
    let open_fast = || {
        db.query_row(
            "SELECT count(*) FROM checkpoints c
             JOIN meta m ON m.key='checkpoint-lanes.'||c.worktree_id, json_each(m.value) j
             WHERE j.key=c.id AND j.value='fast' AND c.id!=? AND end_state IS NULL",
            [&full],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    until(|| open_fast() == 2);
    r.put("../done-x", "");
    let out = forced.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let forced_text = String::from_utf8(out.stdout).unwrap();
    let forced_id = forced_text.split_whitespace().nth(1).unwrap().to_owned();
    assert_ne!(forced_id, full);
    assert_ne!(forced_id, plain);
    until(|| {
        db.query_row(
            "SELECT count(*) FROM checkpoints WHERE id IN (?,?) AND end_state='completed'",
            [&plain, &forced_id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
            == 2
    });
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM checkpoints WHERE id=? AND end_state IS NULL",
            [&full],
            |row| row.get::<_, i64>(0),
        )
        .unwrap(),
        1
    );
    r.put("../done-z", "");
    until(|| {
        db.query_row(
            "SELECT count(*) FROM checkpoints WHERE id=? AND end_state='completed'",
            [&full],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
            == 1
    });
    assert_eq!(
        db.query_row("SELECT count(*) FROM runs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        fs::read_to_string(r.root.join("../started-x")).unwrap(),
        "1"
    );
    assert_eq!(
        fs::read_to_string(r.root.join("../started-z")).unwrap(),
        "1"
    );
}
