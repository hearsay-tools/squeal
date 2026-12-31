//! 032-1220. Hooks and `status --wait` compare the results with the disk also
//! while the look that closes the listing after a run is due.
use super::git_look::commit;
use super::*;
use squeal_engine::assembly::{FileStatus, Standing};

/// A run that no edit asks for waits until nothing was edited for a while, so
/// the clock of these engines is fast.
fn now() -> u64 {
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    20 * START.elapsed().as_millis() as u64
}

fn sibling(e: &WorktreeEngine) -> FileStatus {
    let files = e.status().files;
    let found = files.into_iter().find(|f| f.file.path == "b.test.mjs");
    found.unwrap()
}

/// The key of `b.test.mjs` once both results count.
fn settles(e: &mut WorktreeEngine) -> String {
    until_in(30, || {
        pump(e, now());
        let files = e.status().files;
        let counts = |f: &FileStatus| f.current && f.known.is_some();
        e.control().ready && files.len() == 2 && files.iter().all(counts)
    });
    sibling(e).key
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_comparison_before_the_closing_look_finds_a_file_that_git_no_longer_ignores() {
    let t = Scratch::new("closing-look");
    let body = "fs.readFileSync(fs.readFileSync('pick.txt','utf8'));";
    let tracked = ["pick.txt", "one.txt", "two.txt", "data/a.txt"];
    scratch::project(&t, "", &tracked, &["data/x.extra"], body);
    scratch::spec(&t, "b.test.mjs", "fs.readdirSync('data');");
    t.write("pick.txt", "one.txt");
    t.write(
        "squeal.config.json",
        r#"{"inputs":["data/**"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    // Nobody tells of an edit of this list: it lies outside the worktree.
    let list = t.0.join("ignored");
    fs::write(&list, "*.extra\n").unwrap();
    scratch::git(&t, &["config", "core.excludesFile", list.to_str().unwrap()]);
    commit(&t, "first");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let before = settles(&mut e);

    // This run reads a file that no key names yet, so a listing follows it.
    t.write("pick.txt", "two.txt");
    until(|| {
        assert!(pump(&mut e, now()).is_none(), "saved without a listing");
        let c = e.control();
        c.settling && c.standing == Standing::Yes && e.closes_listing()
    });
    assert!(sibling(&e).current);
    fs::write(&list, "").unwrap();
    assert!(!e.confirm_inputs(1_000 + now() as i64).unwrap());

    let after = settles(&mut e);
    assert_ne!(after, before, "the key has the new file");
    e.shutdown().unwrap();
    let mut again = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    assert_eq!(settles(&mut again), after);
    again.shutdown().unwrap();
}
