//! 032-640: a saved fix that is not told yet when the agent edits again. The
//! first hook after that edit proves it by itself and does not ask the engine,
//! which would take the edit in first.
use super::*;
use crate::{hook_read::AFTER_LOOK, registration::AFTER_FRESH_SENT};

impl Bed {
    /// The hook after an edit, and whether it asked the engine.
    fn after_edit(&self) -> (Option<String>, bool) {
        AFTER_FRESH_SENT.set(Some(Box::new(|| ())));
        let told = batch_in(&self.f, &self.id, "s", true).0;
        (told, AFTER_FRESH_SENT.take().is_none())
    }
    /// The agent's edit: its first hook, then the file.
    fn edit(&self, name: &str, text: &str) {
        begins_an_edit(&self.f, &self.id, Some("s"));
        fs::write(self.f.settings.root.join(name), text).unwrap();
    }
    fn count(&self, sql: &str) -> i64 {
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(sql, [], |r| r.get(0))
        })
        .unwrap()
    }
    fn revision(&self) -> i64 {
        self.count("SELECT max(number) FROM revisions")
    }
    /// What the hooks say once the engine works again, up to `text`.
    fn later(&self, text: &str) -> String {
        self.free();
        let mut told = None;
        wait(|| {
            told = batch(&self.f, &self.id).0;
            told.as_ref().is_some_and(|t| t.contains(text))
        });
        told.unwrap()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_is_told_after_an_edit_elsewhere_without_the_engine() {
    let b = bed();
    let revision = b.revision();
    b.edit("y.test.mjs", FAIL);
    let (told, asked) = b.after_edit();
    let told = told.expect("the fix");
    assert!(told.contains("FAIL -> PASS"), "{told}");
    let header = format!("Recorded at revision {revision}; workspace not confirmed.");
    assert!(told.contains(&header), "{told}");
    assert!(!asked, "a question to the engine");
    assert_eq!(b.after_edit().0, None);
}

/// The engine has taken in what came after the last hook. It answers at once,
/// and its proof says more than "workspace not confirmed".
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_that_is_the_edit_itself_is_confirmed_by_the_engine() {
    let b = bed();
    b.free();
    let (told, asked) = b.after_edit();
    let told = told.expect("the fix");
    assert!(told.contains("FAIL -> PASS"), "{told}");
    assert!(asked && !told.contains("not confirmed"), "{told}");
}

/// It says nothing of the edit, so a later hook still has to.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_no_test_reads_is_named_after_the_fix() {
    let b = bed();
    b.edit("other.mjs", "export default 1;");
    let (told, asked) = b.after_edit();
    let told = told.expect("the fix");
    assert!(told.contains("FAIL -> PASS") && !asked, "{told}");
    assert!(!told.contains("other.mjs"), "{told}");
    let told = b.later("No result for other.mjs");
    assert!(!told.contains("FAIL -> PASS"), "{told}");
}

/// Before the look at the disk, and between it and the message.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_of_an_input_beside_the_proof_withholds_the_fix() {
    for seam in [&BEFORE_LOOK, &AFTER_LOOK] {
        let b = bed();
        b.edit("y.test.mjs", FAIL);
        let dep = b.f.settings.root.join("lib/dep.mjs");
        seam.set(Some(Box::new(move || {
            fs::write(dep, "export default 2;").unwrap();
        })));
        assert_eq!(b.after_edit().0, None);
        assert!(seam.take().is_none());
        // The test runs again with the new input, and passes.
        b.later("FAIL -> PASS");
    }
}

/// A failure keeps the engine's proof, and the fix beside it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_to_tell_asks_the_engine_first() {
    let b = bed();
    b.free();
    b.edit("y.test.mjs", FAIL);
    let refresh = Request::Refresh {
        root: b.f.settings.root.clone(),
        registration: b.id.clone(),
        files: true,
    };
    b.f.service.dispatch(refresh, end()).unwrap();
    wait(|| b.count("SELECT count(*) FROM known_states WHERE outcome='fail'") > 0);
    let (told, asked) = b.after_edit();
    let told = told.expect("both");
    assert!(told.contains("y.test.mjs"), "{told}");
    assert!(asked, "no question to the engine");
}

/// A first pass that is owed beside the fix (032-685). Neither the hook before
/// the edit nor the message takes it as told unseen, and none of the three is
/// told twice.
#[test]
#[ignore = "requires paired Node executables"]
fn a_first_pass_beside_the_fix_is_marked_and_its_failure_is_told_once() {
    let b = bed();
    b.free();
    fs::write(b.f.settings.root.join("z.test.mjs"), PASS).unwrap();
    wait(|| {
        b.count("SELECT count(*) FROM known_states JOIN checks c ON c.id=check_id WHERE test_path='z.test.mjs' AND validity='current'") > 1
    });
    fs::write(&b.busy, "").unwrap();
    // First passes that session `s` has not taken as told yet.
    let owed = || {
        let key = Key::new(
            &squeal_store::layout::worktree_id_of_real_path(b.f.settings.root.to_str().unwrap()),
            "s",
            "main",
        );
        let mark = writer::snapshot(&b.f.service.scratch, StoreKind::Main, |tx| {
            key.unwrap().resolve(tx)?.unwrap().told_up_to(tx)
        });
        b.count("SELECT max(id) FROM state_born") - mark.unwrap().unwrap()
    };
    let before = owed();
    assert!(before > 0);
    b.edit("y.test.mjs", FAIL);
    assert_eq!(owed(), before);
    let (told, asked) = b.after_edit();
    let told = told.expect("the fix");
    assert!(told.contains("FAIL -> PASS") && !asked, "{told}");
    assert!(!told.contains("  [app] z.test.mjs"), "{told}");
    assert_eq!(b.after_edit().0, None);
    assert_eq!(owed(), 0);
    fs::write(b.f.settings.root.join("z.test.mjs"), FAIL).unwrap();
    let told = b.later("FAIL  [app] z.test.mjs");
    assert!(!told.contains("FAIL -> PASS"), "{told}");
    assert_eq!(told.matches("  [app] z.test.mjs").count(), 1, "{told}");
    assert_eq!(told.matches("FAIL  [app] y.test.mjs").count(), 1, "{told}");
    assert_eq!(batch(&b.f, &b.id).0, None);
}

/// The report of a commit waits for the engine (032-690), the fix does not.
#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_beside_an_owed_commit_is_told_without_the_engine() {
    let b = bed();
    b.store(COMMIT);
    let marked = || b.count("SELECT count(*) FROM meta WHERE key LIKE 'commit-told:%'") > 0;
    b.edit("other.mjs", "export default 1;");
    let (told, asked) = b.after_edit();
    let told = told.expect("the fix");
    assert!(told.contains("FAIL -> PASS") && !asked, "{told}");
    assert_eq!(b.after_edit().0, None);
    assert!(!marked());
    let told = b.later("No result for other.mjs");
    assert!(!told.contains("FAIL -> PASS"), "{told}");
    wait(|| batch(&b.f, &b.id).0.is_none() && marked());
}
