use super::*;

pub(super) fn configure_lookup() -> Repo {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
            "coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}"#,
    )
    .unwrap();
    r
}

pub(super) fn lookup_only() -> Repo {
    let r = configure_lookup();
    r.run(&["start"], 0);
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let snapshot = r.status(&["x.test.mjs"], 3);
        if snapshot["selection"]["reason"] == "not-current" {
            break;
        }
        assert!(Instant::now() < until, "{snapshot:?}");
    }
    r
}

#[test]
fn cancelled_retry_is_not_asked_again() {
    let r = lookup_only();
    r.run(&["stop"], 0);
    r.run(&["retry", "x.test.mjs"], 0);
    r.run(&["retry", "--cancel", "x.test.mjs"], 0);
    r.run(&["start"], 0);
    let s = r.status(&["--wait", "3000", "x.test.mjs"], 3);
    assert!(s["selection"]["asked"].is_null());
    assert_eq!(s["wait"]["outcome"], "settled");
    assert_eq!(s["selection"]["reason"], "not-current");
    // Older writers left only the request. Reading it backfills the fact,
    // which must block another wait even after the request itself is trimmed.
    let db = db(&r);
    for key in ["retries-asked", "retries"] {
        assert_eq!(
            db.execute("DELETE FROM meta WHERE key=?", [key]).unwrap(),
            1
        );
        let s = r.status(&["--wait=3000", "x.test.mjs"], 3);
        assert_eq!(s["selection"]["reason"], "not-current");
        assert!(s["selection"]["asked"].is_null());
    }
}

pub(super) fn db(r: &Repo) -> rusqlite::Connection {
    rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap()
}

#[test]
fn a_live_claim_does_not_get_a_second_run() {
    let r = lookup_only();
    let db = db(&r);
    db.execute_batch("BEGIN IMMEDIATE;
        INSERT INTO worktrees SELECT 'second',root||'-second',common_dir,0,registered_at,
            'socket',0,unixepoch()*1000,60000,'1' FROM worktrees LIMIT 1;
        INSERT INTO main.test_file_keys SELECT 'second',project,path,key,revision,'running' FROM test_file_keys LIMIT 1;
        COMMIT;").unwrap();
    let s = r.status(&["--wait=3000", "x.test.mjs"], 3);
    assert!(s["selection"]["asked"].is_null());
    // 032-1223: that run can still give the verdict.
    assert_eq!(s["wait"]["outcome"], "timeout");
}

#[test]
fn simultaneous_waits_store_and_report_one_ask() {
    let r = lookup_only();
    let waits = [(); 2].map(|_| {
        r.cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(["status", "--json", "--wait=10000", "x.test.mjs"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    });
    let mut asked = 0;
    for child in waits {
        let output = child.wait_with_output().unwrap();
        assert!(matches!(output.status.code(), Some(0 | 3)), "{output:?}");
        let s = parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
        if !s["selection"]["asked"].is_null() {
            asked += 1;
            assert!(output.status.success(), "{output:?}");
            let records = s["selection"]["asked"].as_array().unwrap();
            assert_eq!(records.len(), 1);
            let ask = &records[0];
            assert_eq!(ask["path"], "x.test.mjs");
            // Result publication may precede the retry drain's terminal CAS.
            if ask["pending"].as_bool().unwrap() {
                assert!(ask["outcome"].is_null());
            } else {
                assert_eq!(ask["outcome"], "passed");
            }
        }
    }
    assert_eq!(asked, 1);
    for key in ["retries", "retries-asked"] {
        let rows: String = db(&r)
            .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
            .unwrap();
        assert_eq!(parse(&rows).unwrap().as_array().unwrap().len(), 1);
    }
}

#[test]
fn a_busy_writer_spends_only_the_remaining_wait_and_commits_nothing() {
    let r = lookup_only();
    let db = db(&r);
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let start = Instant::now();
    let s = r.status(&["--wait=300", "x.test.mjs"], 3);
    assert!(start.elapsed() < Duration::from_secs(3));
    db.execute_batch("ROLLBACK").unwrap();
    assert_eq!(s["wait"]["outcome"], "timeout");
    assert!(s["selection"]["asked"].is_null());
    assert_eq!(s["selection"]["testFiles"][0]["state"], "unknown");
}

#[test]
fn a_delayed_refresh_times_out_but_a_synced_unknown_settles() {
    let r = lookup_only();
    let before = r.status(&["--wait=3000", "."], 3);
    assert_eq!(before["wait"]["outcome"], "settled");
    assert_eq!(before["selection"]["reason"], "not-current");
    // The edit requires the daemon's Refresh to publish a new revision. Pin
    // the old unknown cut in WAL until the wait returns, without sleep races.
    let db = db(&r);
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test'; test('edited',()=>{});",
    )
    .unwrap();
    let delayed = r.status(&["--wait=300", "."], 3);
    db.execute_batch("ROLLBACK").unwrap();
    assert_eq!(delayed["wait"]["outcome"], "timeout");
    assert_eq!(delayed["selection"]["reason"], "unsynced");
    assert_eq!(delayed["revision"], before["revision"]);
}

#[test]
fn a_failed_batch_does_not_publish_facts_or_report_an_ask() {
    let r = lookup_only();
    let db = db(&r);
    db.execute_batch(
        "CREATE TRIGGER reject_retry BEFORE INSERT ON meta
        WHEN NEW.key='retries' BEGIN SELECT RAISE(ABORT,'no retry'); END;",
    )
    .unwrap();
    let s = r.status(&["--wait=3000", "x.test.mjs"], 3);
    assert!(s["selection"]["asked"].is_null());
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM meta WHERE key IN ('retries','retries-asked')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn a_linked_native_claim_prevents_a_second_start_and_an_ask() {
    let r = configure_lookup();
    fs::write(
        r.root.join("x.test.mjs"),
        r#"import test from 'node:test'; import fs from 'node:fs'; import path from 'node:path';
        test('gate', async () => {
          fs.writeFileSync('../started-'+path.basename(process.cwd()), '');
          for (let i=0; i<200 && !fs.existsSync('../done'); i++)
            await new Promise(resolve => setTimeout(resolve,50));
        });"#,
    )
    .unwrap();
    for args in [
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qam",
            "gate",
        ][..],
        &["worktree", "add", "-q", "--detach", "../b"],
    ] {
        assert!(r.cmd("git").args(args).status().unwrap().success());
    }
    let b = r.home.join("b");
    fs::create_dir(b.join("node_modules")).unwrap();
    let in_b = |args: &[&str]| {
        r.cmd(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(&b)
            .args(args)
            .output()
            .unwrap()
    };
    assert!(in_b(&["start"]).status.success());
    r.run(&["start"], 0);
    let db = db(&r);
    let count = |sql| db.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
    let until = |check: &dyn Fn() -> bool| {
        let end = Instant::now() + Duration::from_secs(10);
        while !check() {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    until(&|| count("SELECT count(key) FROM test_file_keys") == 2);
    assert_eq!(count("SELECT count(DISTINCT key) FROM test_file_keys"), 1);
    r.run(&["run", "tests"], 0);
    until(&|| r.home.join("started-repo").exists());
    std::thread::sleep(Duration::from_millis(350));
    assert_eq!(
        count("SELECT count(*) FROM test_file_keys WHERE pending='running'"),
        1
    );
    let out = in_b(&["status", "--wait", "1200", "--json", "x.test.mjs"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let snapshot = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
    assert!(snapshot["selection"]["asked"].is_null(), "{snapshot:?}");
    assert_eq!(
        count("SELECT count(*) FROM meta WHERE key IN ('retries','retries-asked')"),
        0
    );
    assert!(!r.home.join("started-b").exists());
    fs::write(r.home.join("done"), "").unwrap();
    until(&|| count("SELECT count(*) FROM runs WHERE end_state='completed'") > 0);
    assert_eq!(
        count("SELECT count(*) FROM test_file_keys WHERE pending IS NOT NULL"),
        0
    );
    assert!(in_b(&["stop"]).status.success());
    assert_eq!(count("SELECT count(*) FROM runs"), 1);
    assert!(!r.home.join("started-b").exists());
}

#[test]
fn a_starting_server_is_not_absent_after_the_snapshot_budget() {
    use squeal_daemon::launch::ServerGuard;
    struct Starting;
    impl socket::Handler for Starting {
        fn handle(&self, _: Request, _: Instant) -> socket::Reply {
            unreachable!("only the starting greeting is available")
        }
    }
    let r = Repo::new();
    let mut child = r.start();
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    r.stop();
    assert!(child.wait().unwrap().success());
    let layout = r.layout().unwrap();
    let guard = ServerGuard::acquire(&layout).unwrap();
    let server = socket::Server::bind(
        &layout,
        guard.lifetime_file(),
        std::sync::Arc::new(Starting),
    )
    .unwrap();
    let start = Instant::now();
    let result = r.status(&["--wait=1300", "x.test.mjs"], 3);
    assert!(start.elapsed() >= Duration::from_millis(1250));
    assert_eq!(result["selection"]["result"], "none");
    server.close().unwrap();
}
