//! 032-1188. One clone, two worktrees, an edit during the one-time reset.
use super::*;

fn primed() -> (Held, [PathBuf; 2]) {
    let mut held = Held::new();
    let trees = [held.root.clone(), held.worktree("second")];
    held.release();
    for tree in &trees {
        let out = held.hook(
            tree,
            Form::Interactive,
            "session-start",
            "SessionStart",
            object! {"session_id" => "earlier"},
        );
        assert!(out.status.success(), "{out:?}");
    }
    let db = rusqlite::Connection::open(held.root.join(".git/squeal/store.sqlite")).unwrap();
    let by = Instant::now() + Duration::from_secs(15);
    while db
        .query_row(
            "SELECT count(*) FROM meta WHERE key GLOB 'dev.ledger.*.stamp'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
        != 2
    {
        assert!(Instant::now() < by, "no earlier scan");
        thread::sleep(Duration::from_millis(20));
    }
    let scratch = held.scratch();
    let owner = socket::ping(&scratch, by).unwrap();
    socket::call(&scratch, &owner, &Request::Shutdown, by)
        .unwrap()
        .unwrap();
    held.daemon.take().unwrap().join().unwrap().unwrap();
    db.execute_batch("DELETE FROM meta WHERE key='dev.upgrade.032-1108'; INSERT INTO meta VALUES('remote-machine:old','{}');").unwrap();
    held.gate = Arc::default();
    (held.held(true), trees)
}

#[test]
fn a_cold_start_says_only_what_it_knows() {
    let (held, trees) = primed();
    let began = Instant::now();
    let out = held.hook(
        &trees[0],
        Form::Interactive,
        "session-start",
        "SessionStart",
        object! {},
    );
    let took = began.elapsed();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("Preparing the old store once; no test has been checked yet.")
            && !text.contains("Known failures"),
        "{took:?} {out:?}"
    );
    assert!(took < BUDGET, "{took:?}");
    held.release();
    let by = Instant::now() + Duration::from_secs(8);
    while held.lifecycle() != Some(Lifecycle::Ready) {
        assert!(Instant::now() < by);
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_cold_start_tells_edits_during_reset_after_their_results_exist() {
    let (held, trees) = primed();
    for (n, tree) in trees.iter().enumerate() {
        let out = held.hook(
            tree,
            Form::Interactive,
            "session-start",
            "SessionStart",
            object! {},
        );
        assert!(out.status.success(), "{out:?}");
        fs::write(
            tree.join("x.test.mjs"),
            FAILING.replace("intentional", &format!("intentional {n}")),
        )
        .unwrap();
    }
    assert_eq!(held.lifecycle(), Some(Lifecycle::Starting));
    held.release();
    let by = Instant::now() + Duration::from_secs(15);
    while held.lifecycle() != Some(Lifecycle::Ready) || !trees.iter().all(|tree| held.ran(tree)) {
        assert!(
            Instant::now() < by,
            "did not run both edits before the next hook: {:?}",
            trees.each_ref().map(|t| held.ran(t))
        );
        thread::sleep(Duration::from_millis(50));
    }
    let held = &held;
    thread::scope(|s| {
        for tree in &trees {
            s.spawn(move || expect_once(held, tree, Form::Interactive));
        }
    });
}
