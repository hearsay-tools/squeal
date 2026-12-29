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
            "import os, time, pathlib\ndef test_sample():\n    top = pathlib.Path('{}')\n\
             \x20   assert (top/'again').exists()\n    (top/'pid').write_text(str(os.getpid()))\n\
             \x20   while (top/'again').exists(): time.sleep(.01)\n",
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
    let checks = count(&t, "checked") + count(&t, "asked");
    w.settled();
    assert_eq!(w.said(FILE)[2..], [PASS]);
    assert_ne!(w.batches[0].files[0].key, w.batches[2].files[0].key);
    assert_eq!(count(&t, "listed"), 1, "{:?}", calls(&t));
    assert_eq!(count(&t, "payload"), 1, "{:?}", calls(&t));
    assert_eq!(checks, 0, "{:?}", calls(&t));
    w.e.shutdown().unwrap();
}
