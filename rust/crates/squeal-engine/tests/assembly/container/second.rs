//! A fix while the container is still taking a second look (032-1065).
use super::kept::{calls, count, forget};
use super::*;
use crate::lanes::{FAIL, PASS, Watched};

const FILE: &str = "test_sample.py";

// Like the store, ask for a second look only after saving the failure. The
// second would pass at the same key if it were allowed to finish.
fn held(t: &Scratch) -> Watched {
    fs::write(t.0.join("daemon"), "").unwrap();
    let reg = fixture(t);
    allow(t, true);
    t.write(
        FILE,
        &format!(
            "import os, time, pathlib, signal\ndef test_sample():\n    top = pathlib.Path('{}')\n\
             \x20   assert (top/'again').exists()\n    if (top/'hang').exists():\n\
             \x20       signal.signal(signal.SIGTERM, lambda *_: (top/'term').touch())\n\
             \x20   (top/'pid').write_text(str(os.getpid()))\n\
             \x20   end = time.time() + 15\n\
             \x20   while (top/'again').exists() and time.time() < end: time.sleep(.01)\n",
            t.0.display()
        ),
    );
    let mut w = Watched::new(WorktreeEngine::start(reg, Seed::default(), 0).unwrap());
    w.settled();
    assert_eq!(w.said(FILE), [FAIL]);
    let f = &w.batches[0].files[0];
    fs::write(t.0.join("again"), "").unwrap();
    w.e.owe_second_looks(vec![(f.file.clone(), f.key.clone())]);
    w.until("second look", |_| {
        fs::read_to_string(t.0.join("pid")).is_ok_and(|s| !s.is_empty())
    });
    assert!(!w.e.runs_first_looks());
    forget(t);
    w
}

#[test]
fn a_barred_second_look_needs_no_install_proof() {
    let t = Scratch::new("barred");
    let mut w = held(&t);
    t.write(FILE, "def test_fixed(): pass\n");
    w.until("cut", |w| w.batches.len() == 2);
    let cut = &w.batches[1].files[0];
    assert_ne!(cut.decision, Decision::Accepted);
    assert!(cut.states.is_empty());
    let pid = fs::read_to_string(t.0.join("pid")).unwrap();
    assert!(!PathBuf::from(format!("/proc/{pid}/exe")).exists());
    assert_eq!(count(&t, "listed"), 0, "{:?}", calls(&t));
    let checks = count(&t, "checked") + count(&t, "asked");
    w.settled();
    assert_eq!(w.said(FILE)[2..], [PASS]);
    assert_ne!(w.batches[0].files[0].key, w.batches[2].files[0].key);
    assert_eq!(count(&t, "listed"), 1, "{:?}", calls(&t));
    assert_eq!(count(&t, "payload"), 1, "{:?}", calls(&t));
    assert_eq!(checks, 0, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}

#[test]
fn a_repeat_that_ignores_term_does_not_hold_the_edit_past_cleanup() {
    let t = Scratch::new("hung-repeat");
    fs::write(t.0.join("hang"), "").unwrap();
    let mut w = held(&t);
    let start = Instant::now();
    t.write(FILE, "def test_fixed(): pass\n");
    w.until("new pass", |w| w.said(FILE).last() == Some(&PASS));
    let elapsed = start.elapsed();
    eprintln!("edit through forced cleanup: {elapsed:?}");
    assert!(t.0.join("term").exists());
    // The sweep escalates to KILL after a second, not the 10 s cut timeout.
    assert!(elapsed < Duration::from_secs(8), "{elapsed:?}");
    assert_eq!(w.said(FILE).len(), 3);
    assert!(w.batches[1].files[0].states.is_empty());
    w.e.shutdown().unwrap();
}

/// Change the producer at the boundary between the rejected write and the
/// new listing. No other edit asks for a recheck.
fn cut(t: &Scratch) -> Watched {
    let mut w = held(t);
    t.write(
        FILE,
        "import os\ndef test_new(): assert not os.getenv('PYTEST_DISABLE_PLUGIN_AUTOLOAD')\n",
    );
    w.until("cut", |w| w.batches.len() == 2);
    assert!(!w.e.control().ready);
    assert_eq!(count(t, "payload"), 0);
    w
}

#[test]
fn a_retag_after_cleanup_runs_on_the_new_image() {
    let t = Scratch::new("repeat-tag");
    let mut w = cut(&t);
    for flag in ["rebuilt", "change-env"] {
        fs::write(t.0.join(flag), "").unwrap();
    }
    w.settled();
    assert_eq!(w.said(FILE)[2..], [FAIL]);
    assert!(
        fs::read_to_string(t.0.join("live"))
            .unwrap()
            .contains("sha256:def")
    );
    w.e.shutdown().unwrap();
}

#[test]
fn a_stopped_container_is_replaced_before_the_new_run() {
    let t = Scratch::new("repeat-stop");
    let mut w = cut(&t);
    fs::remove_file(t.0.join("live")).unwrap();
    fs::write(t.0.join("ids"), "").unwrap();
    w.settled();
    assert_eq!(w.said(FILE)[2..], [PASS]);
    assert_eq!(count(&t, "run"), 1);
    assert!(
        fs::read_to_string(t.0.join("live"))
            .unwrap()
            .starts_with("abcd1\t")
    );
    w.e.shutdown().unwrap();
}

#[test]
fn withdrawn_consent_after_cleanup_prevents_the_new_run() {
    let t = Scratch::new("repeat-revoke");
    let mut w = cut(&t);
    allow(&t, false);
    w.until("refused", |w| w.e.control().problem.is_some());
    assert!(!w.e.control().ready);
    assert_eq!(count(&t, "payload"), 0);
    assert_eq!(w.batches.len(), 2);
    w.e.shutdown().unwrap();
}

#[test]
fn a_change_only_inside_the_image_rekeys_the_next_run() {
    let t = Scratch::new("repeat-image");
    let reg = fixture(&t);
    allow(&t, true);
    let site = crate::python::site(&t);
    let image = t.0.join("image");
    let packages = image.join(site.strip_prefix(t.0.join("repo/.venv")).unwrap());
    fs::rename(t.0.join("repo/.venv"), &image).unwrap();
    let config = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
    t.write(
        "squeal.config.json",
        &config.replace(".venv", image.to_str().unwrap()),
    );
    t.write(
        FILE,
        "import pytest\ndef test_it(): assert not hasattr(pytest, 'changed')\n",
    );
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    assert_eq!(first.files[0].states[0].outcome, Outcome::Pass);
    let marker = packages.join("pytest/__init__.py");
    let was = fs::read_to_string(&marker).unwrap();
    fs::write(marker, format!("{was}\nchanged = True\n")).unwrap();
    e.reconcile();
    let after = result(&mut e, 1);
    assert_eq!(after.revision, first.revision);
    assert_ne!(after.files[0].key, first.files[0].key);
    assert_eq!(after.files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}
