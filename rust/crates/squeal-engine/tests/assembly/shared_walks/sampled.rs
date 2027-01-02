//! 032-1413. A new worktree makes some of the walks that it took over, not all.
use super::*;

/// Ready, and nothing is left that it asks its runner for.
#[track_caller]
pub fn rests(e: &mut WorktreeEngine) -> BTreeMap<String, String> {
    until_in(30, || {
        pump(e, 0);
        e.status().ready && !e.status().running && e.quiet().unwrap()
    });
    let files = e.status().files.into_iter();
    files.map(|f| (f.file.path, f.key)).collect()
}
fn sampled(t: &Scratch, store: &Arc<Store>, sample: usize) -> (WorktreeEngine, Said) {
    // No test runs by itself, so only the sample is wanted.
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    let (mut e, said) = start(t, Some(store));
    e.sample_walks(sample);
    (e, said)
}
/// The first worktree with the same configuration.
fn first(t: &Scratch) -> (Arc<Store>, BTreeMap<String, String>) {
    let store = Arc::new(Store::default());
    let (mut e, said) = sampled(t, &store, TESTS);
    let keys = rests(&mut e);
    until_in(10, || {
        said.all().iter().any(|line| line.contains("made here"))
    });
    until_in(10, || store.rows.lock().unwrap().len() == TESTS);
    e.shutdown().unwrap();
    (store, keys)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_worktree_confirms_a_sample_and_rests() {
    let (a, b) = (worktree("sample-a"), worktree("sample-b"));
    let (store, keys) = first(&a);
    let (mut e, said) = sampled(&b, &store, 2);
    assert_eq!(rests(&mut e), keys);
    assert_eq!(e.unconfirmed(), TESTS - 2);
    said.has("6 taken over from other worktrees");
    said.has("4 stand as they were taken over, the others confirmed here");
    said.has("2 the same, 0 not");
    until_in(10, || {
        said.all()
            .iter()
            .any(|line| line.contains("2 of 2 marked as made here"))
    });
    e.shutdown().unwrap();
    // The next daemon knows those two: they are its sample, or a part of it.
    for sample in [2, 3] {
        let (mut e, said) = sampled(&b, &store, sample);
        assert_eq!(rests(&mut e), keys);
        said.has("2 of those taken over were made here before");
        assert_eq!(e.unconfirmed(), TESTS - sample);
        e.shutdown().unwrap();
    }
}

/// Three of six are wrong here, so a sample of four finds one of them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn one_walk_that_is_another_has_all_of_them_confirmed() {
    let (a, b) = (picks("sample-one", "one"), picks("sample-two", "two"));
    let (store, one) = first(&a);
    let (mut e, said) = sampled(&b, &store, 4);
    until_in(30, || {
        pump(&mut e, 0);
        e.unconfirmed() == 0 && e.status().ready
    });
    let keys = rests(&mut e);
    said.has("6 taken over from other worktrees");
    said.has("more that were taken over are made here too");
    e.shutdown().unwrap();
    for (test, key) in &keys {
        let picks = ["t0.", "t1.", "t2."].iter().any(|t| test.starts_with(t));
        assert_eq!(one[test] != *key, picks, "{test}");
    }
}

/// Somebody waits for a file: its walk is made here first, whatever the sample.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_somebody_waits_for_is_confirmed() {
    let (a, b) = (worktree("sample-named-a"), worktree("sample-named-b"));
    let (store, _) = first(&a);
    let (mut e, _) = sampled(&b, &store, 1);
    rests(&mut e);
    let all = e.status().files;
    let taken = all.iter().filter(|f| e.has_unconfirmed(&f.file));
    let named: Vec<_> = taken.map(|f| (f.file.clone(), f.key.clone())).collect();
    assert_eq!(named.len(), TESTS - 1);
    e.await_files(&named[..1]);
    until_in(30, || {
        pump(&mut e, 0);
        !e.has_unconfirmed(&named[0].0)
    });
    assert_eq!(e.unconfirmed(), TESTS - 2);
    assert!(e.has_unconfirmed(&named[1].0));
    e.shutdown().unwrap();
}

/// What an edit leads to is told to the agent, so all of it is confirmed, also
/// where another worktree has made the same edit before.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_an_edit_takes_over_is_confirmed() {
    let (a, b) = (worktree("sample-edit-a"), worktree("sample-edit-b"));
    let (store, _) = first(&a);
    let edit = |t: &Scratch| t.write("src/all.mjs", "export default 2;");
    edit(&a);
    let (mut e, _) = sampled(&a, &store, TESTS);
    let edited = rests(&mut e);
    until_in(10, || store.rows.lock().unwrap().len() == 2 * TESTS);
    e.shutdown().unwrap();

    let (mut e, said) = sampled(&b, &store, 1);
    rests(&mut e);
    assert_eq!(e.unconfirmed(), TESTS - 1);
    edit(&b);
    e.reconcile();
    until_in(30, || {
        pump(&mut e, 0);
        e.unconfirmed() == 0 && e.status().ready && !e.status().running
    });
    let files = e.status().files.into_iter();
    let keys: BTreeMap<_, _> = files.map(|f| (f.file.path, f.key)).collect();
    assert_eq!(keys, edited);
    let all = said.all();
    let taken = all.iter().filter(|line| line.contains("6 taken over from"));
    assert_eq!(taken.count(), 2, "{all:?}");
    e.shutdown().unwrap();
}

/// The same where the edit is taken back: a message says that all is good again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_taking_an_edit_back_takes_over_is_confirmed() {
    let (a, b) = (worktree("sample-undo-a"), worktree("sample-undo-b"));
    let (store, keys) = first(&a);
    let (mut e, said) = sampled(&b, &store, 0);
    assert_eq!(rests(&mut e), keys);
    assert_eq!(e.unconfirmed(), TESTS);
    b.write("src/all.mjs", "export default 2;");
    e.reconcile();
    until_in(30, || {
        pump(&mut e, 0);
        e.unconfirmed() == 0 && e.status().ready && !e.status().running
    });
    assert_ne!(rests(&mut e), keys);
    b.write("src/all.mjs", "export default 1;");
    e.reconcile();
    until_in(30, || {
        pump(&mut e, 0);
        let all = said.all();
        let taken = all.iter().filter(|line| line.contains("6 taken over from"));
        taken.count() == 2 && e.unconfirmed() == 0 && e.status().ready
    });
    assert_eq!(rests(&mut e), keys);
    said.has("6 the same, 0 not");
    e.shutdown().unwrap();
}

/// An install elsewhere, or a new file, has every walk taken over again. Those
/// that are what they were do not count as led to by an edit.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_walk_that_is_taken_over_again_is_not_confirmed_for_that() {
    let (a, b) = (worktree("sample-again-a"), worktree("sample-again-b"));
    let (store, keys) = first(&a);
    let (mut e, said) = sampled(&b, &store, 1);
    assert_eq!(rests(&mut e), keys);
    assert_eq!(e.unconfirmed(), TESTS - 1);
    b.write("src/nobody-reads-this.mjs", "export default 1;");
    e.reconcile();
    until_in(30, || {
        pump(&mut e, 0);
        let all = said.all();
        let taken = all.iter().filter(|line| line.contains("6 taken over from"));
        taken.count() == 2 && e.status().ready && !e.status().running
    });
    assert_eq!(rests(&mut e), keys);
    assert_eq!(e.unconfirmed(), TESTS - 1);
    e.shutdown().unwrap();
}

/// What a wrong walk does that no sample found. It names `one.mjs`, and here the
/// tests read `two.mjs`: an edit of that leads to none of them. That ends once
/// somebody counts on one of them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_wrong_walk_stands_until_somebody_counts_on_a_file() {
    let (a, b) = (picks("believed-one", "one"), picks("believed-two", "two"));
    let (store, one) = first(&a);
    let (mut e, said) = sampled(&b, &store, 0);
    assert_eq!(rests(&mut e), one);
    b.write("src/two.mjs", "export default 'two again';");
    e.reconcile();
    assert_eq!(rests(&mut e), one);
    assert_eq!(e.unconfirmed(), TESTS);

    let files = e.status().files.into_iter();
    let t0 = files.map(|f| (f.file, f.key));
    let t0: Vec<_> = t0.filter(|(f, _)| f.path == "t0.test.mjs").collect();
    e.await_files(&t0);
    until_in(30, || {
        pump(&mut e, 0);
        e.unconfirmed() == 0 && e.status().ready
    });
    let keys = rests(&mut e);
    corrected(&said);
    e.shutdown().unwrap();
    for (test, key) in &keys {
        let picks = ["t0.", "t1.", "t2."].iter().any(|t| test.starts_with(t));
        assert_eq!(one[test] != *key, picks, "{test}");
    }
}

/// Its own runs count on it, so nothing wrong is stored for others.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_wrong_walk_that_no_sample_found_gives_no_stored_result() {
    let (_a, store, one) = picked("believed-save-one");
    let b = picks("believed-save-two", "two");
    assert_eq!(saved(&b, &store, &one, 0).1, Vec::<String>::new());
}
