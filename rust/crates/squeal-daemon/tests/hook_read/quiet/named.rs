//! 032-906: a hook starts, then a result lands, then its text names the
//! failures. The rig starts every session at 5, before all results here.
use super::first::{Name, tells, votes};
use super::*;
use std::collections::BTreeSet;

fn bed() -> Bed {
    let mut bed = Bed::new();
    bed.answers = true;
    bed
}

/// Both checks of a test file end so at `at`, with the step that a run records.
fn ends(bed: &mut Bed, path: &'static str, from: Outcome, at: i64) {
    let (to, kind) = match from {
        Outcome::Pass => (Outcome::Fail, ["pass-to-fail", "pass", "fail"]),
        _ => (Outcome::Pass, ["fail-to-pass", "fail", "pass"]),
    };
    bed.runs(path, to);
    let wt = bed.r.root.clone();
    bed.r.write(move |tx| {
        let sql = "INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,to_fingerprint,revision,at)
            SELECT ?1,id,?3,?4,?5,iif(?5='fail','print',NULL),1,?6 FROM checks WHERE test_path=?2 AND kind!='setup'";
        let [kind, from, to] = kind;
        let step = rusqlite::params![wt, path, kind, from, to, at];
        assert_eq!(tx.execute(sql, step)?, 2);
        Ok(())
    });
}

/// What the next hook of the third session tells, and the one after it nothing.
fn hears(bed: &Bed) -> Vec<(String, bool)> {
    let (told, prepared) = tells(bed, 2);
    assert!(votes(bed, prepared));
    assert!(tells(bed, 2).0.is_empty());
    let files: BTreeSet<_> = (told.into_iter())
        .map(|((path, _), fix): (Name, bool)| (path, fix))
        .collect();
    files.into_iter().collect()
}

#[test]
fn a_failure_that_the_first_text_names_is_not_told_again() {
    let mut bed = bed();
    ends(&mut bed, "a.js", Outcome::Fail, 3);
    ends(&mut bed, "a.js", Outcome::Pass, 200);
    bed.start("late", true);
    assert!(hears(&bed).is_empty());
    // Its fix is told, once.
    ends(&mut bed, "a.js", Outcome::Fail, 300);
    assert_eq!(hears(&bed), [("a.js".into(), true)]);
    bed.r.writers.close().unwrap();
}

/// Results of other runs can be stored after the text and be stamped before the
/// last failure that it names.
#[test]
fn what_the_first_text_could_not_name_is_told_once() {
    let mut bed = bed();
    ends(&mut bed, "a.js", Outcome::Pass, 100);
    ends(&mut bed, "b.js", Outcome::Pass, 3);
    ends(&mut bed, "c.js", Outcome::Pass, 100);
    ends(&mut bed, "d.js", Outcome::Fail, 3);
    ends(&mut bed, "e.js", Outcome::Pass, 200);
    bed.start("late", true);
    // Named, passed and failed again with the same text.
    for path in ["a.js", "b.js"] {
        ends(&mut bed, path, Outcome::Fail, 110);
        ends(&mut bed, path, Outcome::Pass, 120);
    }
    ends(&mut bed, "c.js", Outcome::Fail, 110);
    ends(&mut bed, "d.js", Outcome::Pass, 110);
    let owed = [
        ("a.js", false),
        ("b.js", false),
        ("c.js", true),
        ("d.js", false),
    ];
    assert_eq!(hears(&bed), owed.map(|(path, fix)| (path.to_owned(), fix)));
    bed.r.writers.close().unwrap();
}
