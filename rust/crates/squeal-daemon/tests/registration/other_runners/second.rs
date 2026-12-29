//! The writer's second-look decision after an edit in a container (032-1065).
use super::*;

// The repeat would pass, unlike the first run. Its switch is outside the tree.
fn held() -> (Two, Handle) {
    let two = Two::new(PytestInContainer, "");
    let root = &two.repo.root;
    let home = root.parent().unwrap();
    two.write(
        root,
        &format!(
            "import time, pathlib\ndef test_it():\n    top = pathlib.Path('{}')\n\
             \x20   if not (top/'failed').exists():\n        (top/'failed').touch()\n\
             \x20       assert False\n    (top/'entered').touch()\n    end = time.time() + 15\n\
             \x20   while not (top/'go').exists() and time.time() < end: time.sleep(.01)\n",
            home.display()
        ),
    );
    let h = two.start(root);
    wait(|| home.join("entered").exists());
    (two, h)
}

fn news(two: &Two) -> Vec<String> {
    two.repo.read(|tx| {
        tx.prepare(
            "SELECT t.kind FROM transitions t JOIN checks c ON t.check_id=c.id
             WHERE c.kind='test' ORDER BY t.id",
        )?
            .query_map([], |r| r.get(0))?
            .collect()
    })
}

#[test]
fn a_repeat_after_an_unrelated_edit_still_reports_a_flake() {
    let (two, h) = held();
    let root = &two.repo.root;
    fs::write(root.join("another.txt"), "unrelated").unwrap();
    wait(|| h.last().unwrap().revision > 0);
    fs::write(root.parent().unwrap().join("go"), "").unwrap();
    assert!(!failed(&current(&h, None)));
    assert_eq!(news(&two), ["first-seen-fail", "fail-to-pass"]);
    let notes: String = two.repo.read(|tx| {
        tx.query_row("SELECT value FROM meta WHERE key='flaky-checks'", [], |r| {
            r.get(0)
        })
    });
    let notes = squeal_json::parse(&notes).unwrap();
    let note = notes.as_object().unwrap().iter().next().unwrap().1;
    assert_eq!(note["from"], "fail");
    assert_eq!(note["to"], "pass");
    assert_eq!(two.runs(root), 2);
    end_all([h]);
}

#[test]
fn a_late_pass_of_a_barred_repeat_never_reaches_the_store() {
    let (two, h) = held();
    let root = &two.repo.root;
    two.write(root, "def test_it(): assert False\n");
    wait(|| h.last().unwrap().revision > 0);
    fs::write(root.parent().unwrap().join("go"), "").unwrap();
    wait(|| two.runs(root) >= 3);
    assert!(failed(&current(&h, None)));
    end_all([h]);
    assert!(!news(&two).iter().any(|kind| kind == "fail-to-pass"));
}
