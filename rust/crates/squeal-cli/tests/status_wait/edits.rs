//! 032-1174: an unanswered comparison is not proof of an old pass.
use super::{Repo, fs};

const TEST: &str = "x.test.mjs";

#[test]
fn unconfirmed_edit_never_presents_the_old_pass_as_current() {
    let r = Repo::new();
    r.run(&["warmup"], 0);
    let before = r.status(&[TEST], 0);
    assert_eq!(before["selection"]["testFiles"][0]["verdict"], "pass");
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    fs::write(
        r.root.join(TEST),
        "import test from 'node:test'; test('edited',()=>{throw Error('edited')});",
    )
    .unwrap();
    for args in [&["--wait=0", TEST][..], &["--wait=300", TEST], &[TEST]] {
        let v = r.status(args, 3);
        let s = &v["selection"];
        assert_eq!(v["revision"], before["revision"]);
        assert_eq!(s["reason"], "unsynced");
        assert_eq!(s["testFiles"][0]["state"], "unseen-edit", "{s}");
        assert_eq!(s["testFiles"][0]["edited"][0], TEST);
        assert_eq!(s["unseen"][0]["readers"][0], TEST);
        assert_ne!(s["unseen"][0]["why"], "no daemon");
        assert!(s["testFiles"][0]["verdict"].is_null());
        assert_eq!(s["verdict"], before["selection"]["verdict"]);
    }
    let focused = r.status(&["--wait=0", TEST, "--check", "pass"], 3);
    assert!(focused["selection"]["focused"].is_null());
    let text = r.run(&["status", "--wait=0", TEST], 3);
    assert!(text.contains("Edited, not tested yet"), "{text}");
    assert!(
        !text.contains("test file current") && !text.contains("Current ("),
        "{text}"
    );
    db.execute_batch("ROLLBACK").unwrap();
    let after = r.status(&["--wait=20000", TEST], 1);
    assert_eq!(after["selection"]["testFiles"][0]["verdict"], "fail");
    let same = r.status(&["--wait=0", TEST], 3);
    assert_eq!(same["selection"]["testFiles"][0]["verdict"], "fail");
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    fs::write(r.root.join(TEST), "// fixed").unwrap();
    let fixing = r.status(&["--wait=0", TEST], 3);
    assert_eq!(fixing["selection"]["testFiles"][0]["state"], "unseen-edit");
    assert_eq!(fixing["knownFailures"][0]["summary"], "edited");
    assert_eq!(fixing["selection"]["unseen"][0]["why"], "not synced");
    let text = r.run(&["status", "--wait=0", TEST], 3);
    assert!(
        text.contains("edited") && !text.contains(", current"),
        "{text}"
    );
}
