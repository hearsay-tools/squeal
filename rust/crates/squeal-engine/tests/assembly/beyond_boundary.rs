//! 032-546: a run read a path that did not exist, inside a nested checkout.
//! Git says nothing when the file appears, so every comparison looks itself.
use super::*;

fn passed(name: &str, ignored: bool) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    fs::create_dir_all(t.0.join("repo/nest/.git")).unwrap();
    if ignored {
        t.write(".gitignore", "nest/\n");
    }
    let e = observed(&t, "nest/file");
    (t, e)
}
/// An engine whose only test has passed and once read this path.
fn observed(t: &Scratch, path: &str) -> WorktreeEngine {
    let evidence = object! {"observed" => array![object! {
        "testFile" => object! {"project" => "app", "path" => "a.test.mjs"},
        "paths" => array![path], "directories" => array![]
    }]};
    let seed = Seed {
        observed: Some(evidence),
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    let batch = result(&mut e, 0);
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert_eq!(batch.files[0].states[0].outcome, Outcome::Pass);
    assert!(current(&e) && e.confirm_inputs(1000).unwrap());
    e
}
/// What a hook asks right after a full confirmation.
fn reconfirm(e: &mut WorktreeEngine) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if let Some(ok) = e.poll_reconfirm_inputs(1000, end).unwrap() {
            return ok;
        }
    }
}
fn current(e: &WorktreeEngine) -> bool {
    e.status().files[0].current
}
fn settle(e: &mut WorktreeEngine, now: u64) {
    until(|| {
        pump(e, now);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        e.control().ready && e.pending().is_none()
    });
}
/// Once keyed without the read, the answer holds: no withdrawal for ever.
fn stays_withheld(mut e: WorktreeEngine, old: &str, now: u64) {
    settle(&mut e, now);
    assert_ne!(e.status().files[0].key, old);
    assert!(e.confirm_inputs(1001).unwrap());
    assert!(e.confirm_inputs(1002).unwrap());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_confirmation_sees_a_file_that_appeared_in_a_nested_checkout() {
    for ignored in [true, false] {
        let (t, mut e) = passed(if ignored { "ignored" } else { "plain" }, ignored);
        let old = e.status().files[0].key.clone();
        // A directory is no file to read, and changes nothing.
        fs::create_dir(t.0.join("repo/nest/file")).unwrap();
        assert!(e.confirm_inputs(1000).unwrap());
        fs::remove_dir(t.0.join("repo/nest/file")).unwrap();
        t.write("nest/file", "now");
        assert!(!e.confirm_inputs(1000).unwrap(), "ignored: {ignored}");
        assert!(e.pending_pass_changed());
        pump(&mut e, 0);
        assert!(!current(&e));
        stays_withheld(e, &old, 0);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_periodic_pass_sees_it_without_a_hook() {
    let (t, mut e) = passed("periodic", true);
    let old = e.status().files[0].key.clone();
    t.write("nest/file", "now");
    // The timer's own pass: `reconcile()` would key everything again anyway.
    pump(&mut e, 30_000);
    assert!(!current(&e));
    stays_withheld(e, &old, 30_000);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_sleeping_worktree_wakes_for_it() {
    let (t, mut e) = passed("quiet", true);
    let old = e.status().files[0].key.clone();
    assert!(e.quiet().unwrap());
    pump(&mut e, 30_000);
    assert!(e.control().quiet);
    t.write("nest/file", "now");
    pump(&mut e, 60_000);
    assert!(!e.control().quiet);
    stays_withheld(e, &old, 60_000);
}

/// The watch hears the first level of a nested checkout at most, so the short
/// form looks itself. It learns of a checkout made around a known absence, too
/// (032-549).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_repeated_confirmation_sees_it_too() {
    for later in [false, true] {
        let t = Scratch::new(if later { "again-later" } else { "again" });
        let git = t.0.join("repo/nest/.git");
        fs::create_dir_all(t.0.join("repo/nest/deep")).unwrap();
        t.write(".gitignore", "nest/\n");
        if !later {
            fs::create_dir(&git).unwrap();
        }
        let mut e = observed(&t, "nest/deep/file");
        assert!(reconfirm(&mut e));
        if later {
            fs::create_dir(&git).unwrap();
            assert!(reconfirm(&mut e));
        }
        assert!(e.confirm_inputs(1000).unwrap());
        assert!(reconfirm(&mut e) && current(&e));
        t.write("nest/deep/file", "now");
        assert!(!reconfirm(&mut e), "later: {later}");
        e.shutdown().unwrap();
    }
}

/// The absence was looked up on disk first, and the checkout made around it later.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_checkout_made_around_a_known_absence_hides_nothing() {
    let (t, mut e) = passed("later", true);
    fs::remove_dir(t.0.join("repo/nest/.git")).unwrap();
    assert!(e.confirm_inputs(1000).unwrap());
    fs::create_dir(t.0.join("repo/nest/.git")).unwrap();
    assert!(e.confirm_inputs(1000).unwrap() && current(&e));
    t.write("nest/file", "now");
    assert!(!e.confirm_inputs(1000).unwrap());
    e.shutdown().unwrap();
}

/// Keying takes the worktree's own `.git` for known. In a linked worktree it
/// is a file, so a second opinion here would withdraw the keys for ever.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_git_file_of_a_linked_worktree_withdraws_nothing() {
    let t = Scratch::new("linked");
    fs::rename(t.0.join("repo/.git"), t.0.join("gitdir")).unwrap();
    t.write(
        ".git",
        &format!("gitdir: {}\n", t.0.join("gitdir").display()),
    );
    let mut e = observed(&t, ".git");
    pump(&mut e, 30_000);
    assert!(current(&e) && e.confirm_inputs(1000).unwrap());
    e.shutdown().unwrap();
}
