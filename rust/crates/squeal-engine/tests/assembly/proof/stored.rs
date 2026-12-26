//! 032-736. A stored result of another worktree, or of an earlier state of
//! this one, at the key of this install.
use super::*;
use squeal_engine::outcomes::Known;
use squeal_store::repos::TestFileRef;
use std::collections::HashMap;

fn start(t: &Scratch) -> WorktreeEngine {
    WorktreeEngine::start(registration(t), Seed::default(), 0).unwrap()
}

/// The result of a run of this state, with the name of another worktree.
fn elsewhere(t: &Scratch) -> Known {
    let mut e = start(t);
    result(&mut e, 0);
    let mut known = e.status().files.remove(0).known.unwrap();
    e.shutdown().unwrap();
    known.run.worktree = "elsewhere".into();
    known
}

/// What the store would answer for `known`, after `meanwhile`.
fn answer(e: &mut WorktreeEngine, known: &Known, meanwhile: impl Fn() + Send + Sync + 'static) {
    let known = known.clone();
    e.dormant_results(move |files| {
        meanwhile();
        let hit = |(_, key): &&(TestFileRef, String)| Some(key) == known.key.as_ref();
        let found = files.iter().filter(hit);
        Ok(found
            .map(|(f, _)| (f.clone(), known.clone()))
            .collect::<HashMap<_, _>>())
    });
}

pub(super) fn finder(t: &Scratch) -> PathBuf {
    let path = site(t).join("finder.py");
    fs::write(site(t).join("extra.pth"), "import finder\n").unwrap();
    fs::write(&path, "# initial\n").unwrap();
    path
}

#[test]
fn stored_pass_is_current_in_the_engine_without_a_run() {
    let t = Scratch::new("stored");
    python(&t);
    let known = elsewhere(&t);
    let mut e = start(&t);
    answer(&mut e, &known, || ());
    inventory(&mut e, |_| {});
    for at in [1234, 1235] {
        let file = e.status().files.remove(0);
        assert!(file.current);
        assert_eq!(file.known.as_ref(), Some(&known));
        assert!(e.confirm_inputs(at).unwrap());
    }
    // Nothing is left to run.
    assert!(e.quiet().unwrap());
    // A later change of the install withdraws it, as it would an own one.
    install(&t);
    assert!(!e.confirm_inputs(1236).unwrap());
    assert!(!e.status().files[0].current);
    e.shutdown().unwrap();
}

/// The key does not hold the finder, so there the result is found at the same
/// key, and only the evidence of the install tells.
#[test]
fn install_that_changes_during_the_lookup_needs_a_run() {
    for at_key in [false, true] {
        let t = Scratch::new("stored-race");
        python(&t);
        let path = finder(&t);
        let known = elsewhere(&t);
        let mut e = start(&t);
        let other = site(&t).join("other.pth");
        answer(&mut e, &known, move || {
            let path = if at_key { &path } else { &other };
            fs::write(path, "# changed meanwhile\n").unwrap();
        });
        inventory(&mut e, |_| {});
        assert!(!e.confirm_inputs(1234).unwrap(), "{at_key}");
        assert!(!e.status().files[0].current, "{at_key}");
        inventory(&mut e, |_| {});
        let file = e.status().files.remove(0);
        assert!(!file.current, "{at_key}");
        assert_eq!(Some(&file.key) == known.key.as_ref(), at_key);
        let own = result(&mut e, 0);
        assert_eq!(own.files[0].decision, Decision::Accepted, "{at_key}");
        let file = e.status().files.remove(0);
        assert!(file.current, "{at_key}");
        assert_ne!(file.known.unwrap().run.worktree, "elsewhere", "{at_key}");
        e.shutdown().unwrap();
    }
}

/// An input that a run makes is missing here, so the present key says nothing.
#[test]
fn key_without_an_input_that_a_run_makes_is_not_looked_up() {
    let t = Scratch::new("stored-input");
    python(&t);
    t.write("squeal.config.json",r#"{"runtimeFiles":[{"project":"py","tests":["test_sample.py"],"paths":["runtime"],"createdByRun":true}],"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"env":{"allowlist":["PATH"]}}"#);
    t.write("runtime", "made\n");
    let known = elsewhere(&t);
    fs::remove_file(t.0.join("repo/runtime")).unwrap();
    let mut e = start(&t);
    answer(&mut e, &known, || panic!("looked up"));
    inventory(&mut e, |_| {});
    let file = e.status().files.remove(0);
    assert_eq!(Some(&file.key), known.key.as_ref());
    assert!(!file.current && file.known.is_none());
    e.shutdown().unwrap();
}

/// In a container the key holds the finder and the image.
#[test]
fn container_that_changes_during_the_lookup_needs_a_run() {
    for image in [false, true] {
        let t = Scratch::new("stored-container");
        python(&t);
        let path = finder(&t);
        container::docker(&t);
        container::allow(&t, true);
        t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"],"python":".venv/bin/python","container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"baseline":{"onStart":"lookup-then-run-missing"},"env":{"allowlist":["PATH"]}}"#);
        let known = elsewhere(&t);
        let mut e = start(&t);
        let rebuilt = t.0.join("rebuilt");
        answer(&mut e, &known, move || {
            let path = if image { &rebuilt } else { &path };
            fs::write(path, "# changed meanwhile\n").unwrap();
        });
        inventory(&mut e, |_| {});
        assert!(!e.confirm_inputs(1234).unwrap(), "{image}");
        assert!(!e.status().files[0].current, "{image}");
        inventory(&mut e, |_| {});
        let file = e.status().files.remove(0);
        assert!(!file.current, "{image}");
        assert_ne!(Some(&file.key), known.key.as_ref(), "{image}");
        e.shutdown().unwrap();
    }
}

/// This engine has seen two installs at one key, so the stored result of an
/// earlier state may be of either.
#[test]
fn undo_after_an_install_change_at_the_same_key_needs_a_run() {
    for change in [false, true] {
        let t = Scratch::new("stored-undo");
        python(&t);
        let path = finder(&t);
        let mut e = start(&t);
        result(&mut e, 0);
        let before = e.status().files.remove(0);
        answer(&mut e, before.known.as_ref().unwrap(), || ());
        if change {
            fs::write(&path, "# another finder\n").unwrap();
            e.reconcile();
            inventory(&mut e, |_| {});
            assert_eq!(e.status().files[0].key, before.key);
        }
        let text = fs::read_to_string(t.0.join("repo/test_sample.py")).unwrap();
        t.write("test_sample.py", &format!("{text}# edit\n"));
        e.reconcile();
        result(&mut e, 0);
        assert_ne!(e.status().files[0].key, before.key);
        t.write("test_sample.py", &text);
        e.reconcile();
        inventory(&mut e, |_| {});
        let back = e.status().files.remove(0);
        assert_eq!(back.key, before.key);
        assert_eq!(back.current, !change);
        e.shutdown().unwrap();
    }
}

/// Wave 8b, B2a, on a result that was taken over: an entry point is renamed
/// while the engine lives.
#[test]
fn registration_rename_withdraws_a_stored_pass_and_restores_it() {
    let t = Scratch::new("stored-rename");
    python(&t);
    let entry = python::plugin(&t);
    let known = elsewhere(&t);
    let mut e = start(&t);
    answer(&mut e, &known, || ());
    inventory(&mut e, |_| {});
    assert!(e.status().files[0].current);
    fs::write(&entry, python::OTHER).unwrap();
    assert!(!e.confirm_inputs(1234).unwrap());
    assert!(!e.status().files[0].current);
    inventory(&mut e, |_| {});
    assert!(e.confirm_inputs(1235).unwrap());
    let file = e.status().files.remove(0);
    assert!(!file.current);
    assert_ne!(Some(&file.key), known.key.as_ref());
    fs::write(entry, python::DEMO).unwrap();
    e.reconcile();
    inventory(&mut e, |_| {});
    let file = e.status().files.remove(0);
    assert_eq!(Some(&file.key), known.key.as_ref());
    assert!(file.current);
    e.shutdown().unwrap();
}

/// B2b on a result that was taken over: a finder changes at the same key.
#[test]
fn finder_change_at_the_same_key_withdraws_a_stored_pass() {
    let t = Scratch::new("stored-finder");
    python(&t);
    let path = finder(&t);
    let known = elsewhere(&t);
    let mut e = start(&t);
    answer(&mut e, &known, || ());
    inventory(&mut e, |_| {});
    assert!(e.status().files[0].current);
    fs::write(path, "# different selection evidence\n").unwrap();
    assert!(!e.confirm_inputs(1234).unwrap());
    inventory(&mut e, |_| {});
    assert!(e.confirm_inputs(1235).unwrap());
    let file = e.status().files.remove(0);
    assert_eq!(Some(&file.key), known.key.as_ref());
    assert!(!file.current);
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    let file = e.status().files.remove(0);
    assert!(file.current);
    assert_ne!(file.known.unwrap().run.worktree, "elsewhere");
    e.shutdown().unwrap();
}
