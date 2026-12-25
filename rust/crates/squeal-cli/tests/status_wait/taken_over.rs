//! 032-649: a wait right after an edit whose result another worktree has.
use super::*;

#[test]
fn a_wait_ends_with_the_result_of_another_worktree() {
    let r = Repo::new();
    let peer = r.home.join("peer");
    let added = r
        .cmd("git")
        .args(["worktree", "add", "-q", "--detach"])
        .arg(&peer)
        .status()
        .unwrap();
    assert!(added.success());
    fs::create_dir(peer.join("node_modules")).unwrap();
    let wait = |root: &PathBuf| {
        let out = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(root)
            .args(["status", "--json", "--wait", "20000", "x.test.mjs"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap()
    };
    let runs = |root: &PathBuf| -> i64 {
        rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite"))
            .unwrap()
            .query_row(
                "SELECT count(*) FROM runs WHERE worktree_id=?",
                [squeal_store::layout::worktree_id_of_real_path(
                    root.to_str().unwrap(),
                )],
                |r| r.get(0),
            )
            .unwrap()
    };
    // The peer first, so that it has a result of its own.
    for root in [&peer, &r.root] {
        let started = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(root)
            .arg("start")
            .status()
            .unwrap();
        assert!(started.success());
        wait(root);
    }
    let before = runs(&peer);
    assert!(before > 0);
    for n in 0..3 {
        let text = format!("import test from 'node:test'; test('pass',()=>{{}});// {n}");
        for root in [&r.root, &peer] {
            fs::write(root.join("x.test.mjs"), &text).unwrap();
            let s = wait(root);
            assert_eq!(s["wait"]["outcome"], "settled", "{s:?}");
            assert_eq!(s["selection"]["result"], "pass", "{s:?}");
            let revision = s["selection"]["testFiles"][0]["state"].clone();
            assert_eq!(revision, "current", "{s:?}");
        }
    }
    assert_eq!(runs(&peer), before);
}

/// 032-655: an own earlier one. A run or a retry that is asked for still runs.
#[test]
fn a_wait_after_an_undo_ends_with_the_own_earlier_result() {
    let r = Repo::new();
    let mut child = r.start();
    let runs = || -> i64 {
        rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite"))
            .unwrap()
            .query_row("SELECT count(*) FROM runs", [], |r| r.get(0))
            .unwrap()
    };
    let test = r.root.join("x.test.mjs");
    let pass = fs::read_to_string(&test).unwrap();
    let fail = "import test from 'node:test'; test('pass',()=>{throw Error('red')});";
    r.status(&["--wait", "20000", "x.test.mjs"], 0);
    fs::write(&test, fail).unwrap();
    r.status(&["--wait", "20000", "x.test.mjs"], 1);
    let ran = runs();
    for (text, code) in [(pass.as_str(), 0), (fail, 1), (&pass, 0)] {
        fs::write(&test, text).unwrap();
        let s = r.status(&["--wait", "20000", "x.test.mjs"], code);
        assert_eq!(s["wait"]["outcome"], "settled", "{s:?}");
    }
    assert_eq!(runs(), ran);
    r.run(&["run", "--all", "--force", "--wait"], 0);
    assert_eq!(runs(), ran + 1);
    // Its set replaced one at the same key, and is again one that shows by its
    // order that it is whole: the clean-up takes the lowest rows of one time.
    let odd: i64 = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite"))
        .unwrap()
        .query_row(
            "SELECT count(*) FROM (SELECT c.kind,min(r.rowid),
             count(DISTINCT r.last_used_at) n FROM results r JOIN checks c ON c.id=r.check_id
             GROUP BY r.key) WHERE kind<>'file' OR n<>1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(odd, 0);
    // Also a failure that came back without a run.
    fs::write(&test, fail).unwrap();
    r.status(&["--wait", "20000", "x.test.mjs"], 1);
    assert_eq!(runs(), ran + 1);
    r.run(&["retry", "x.test.mjs", "--reason", "load"], 0);
    let until = Instant::now() + Duration::from_secs(20);
    while runs() < ran + 2 {
        assert!(Instant::now() < until, "the retry never ran");
        std::thread::sleep(Duration::from_millis(50));
    }
    r.status(&["--wait", "20000", "x.test.mjs"], 1);
    // The forced run's set stands in its turn.
    fs::write(&test, &pass).unwrap();
    r.status(&["--wait", "20000", "x.test.mjs"], 0);
    assert_eq!(runs(), ran + 2);
    r.stop();
    assert!(child.wait().unwrap().success());
}
