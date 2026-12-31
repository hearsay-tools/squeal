//! 032-668: a message beside many known failures. Up to the limits it is the
//! message of a read of all of them; above, it counts those that it did not read.
use super::*;
use crate::results;
use squeal_engine::outcomes::{Check, State};
use squeal_hooks::news::Context;

/// `files` test files, all told as failing, of `checks` checks each and of one
/// check in the first `fixed`. Then those
/// are fixed and the last file fails anew. Returns the message,
/// the one of a read of every failing file, and how many checks the first read.
fn messages(files: usize, fixed: usize, checks: usize) -> (String, String, usize) {
    let (_tmp, s, _writers, mut db, pin, _) = fixture();
    let tx = db.transaction().unwrap();
    tx.execute_batch(
        "DELETE FROM main.known_states; DELETE FROM main.test_file_keys;
        INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');",
    )
    .unwrap();
    let name = |i: usize| format!("f{i:05}.js");
    let ran = (0..files).map(|i| {
        let mut known = witnesses::peer();
        known.states = (0..if i < fixed { 1 } else { checks })
            .map(|n| State {
                check: Check::Test(format!("case {n}").into()),
                outcome: if i < fixed {
                    Outcome::Pass
                } else {
                    Outcome::Fail
                },
                duration_ms: None,
                summary: None,
                location: None,
                fingerprint: (i >= fixed).then(|| "print".into()),
            })
            .collect();
        (TestFileRef::new("p", name(i)), known)
    });
    let ran = ran.collect();
    for i in 0..files {
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES ('w','p',?,'A',1,NULL)",
            [name(i)],
        )
        .unwrap();
    }
    let (kept, _) = results::dormant::adopt(&tx, "w", &ran, 1, 1).unwrap();
    assert!(kept.is_empty());
    let last = name(files - 1);
    tx.execute(
        "INSERT INTO consumer_views SELECT 'w','a','main',id,'fail','print',5 FROM checks
         JOIN known_states ON check_id=id WHERE test_path!=?",
        [&last],
    )
    .unwrap();
    let fixes = (0..fixed).map(|i| (name(i), "fail-to-pass", "fail", "pass"));
    for (path, kind, from, to) in fixes.chain([(last, "pass-to-fail", "pass", "fail")]) {
        tx.execute(
            "INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,to_fingerprint,revision,at)
             SELECT 'w',id,?2,?3,?4,iif(?4='fail','print',NULL),1,9 FROM checks WHERE test_path=?1",
            [path.as_str(), kind, from, to],
        )
        .unwrap();
    }
    // The mark tells the last file as passed.
    let told = Entry {
        outcome: Outcome::Pass,
        fingerprint: None,
        told_at: 5,
    };
    let new: i64 = tx
        .query_row("SELECT max(id) FROM checks", [], |r| r.get(0))
        .unwrap();
    let view = pin.view(&tx).unwrap();
    assert!(
        view.commit_complete(&tx, &[(new, Some(told))], &[], 5)
            .unwrap()
    );
    tx.commit().unwrap();
    let roots = news::TempRoots::new(&["/tmp"]);
    let text = |read: Read| {
        let context = Context {
            unread_failing: read.rest().failing,
            ..Default::default()
        };
        let plan = news::plan(&read.snapshot(&roots), None);
        let text = news::render(&plan, &"squeal".into(), 100_000, &context);
        text.unwrap().to_string()
    };
    writer::snapshot(&s, Main, |tx| {
        let all = concerned::files(tx, &pin, false)?.unwrap();
        assert_eq!(all.len(), files);
        let told = cache::told(tx, &pin, 10, None, false)?;
        let read = told.rows.states.len();
        let all = cache::limited(tx, &pin, 10, all, None, false)?;
        Ok((text(told), text(all), read))
    })
    .unwrap()
}

#[test]
fn up_to_the_limits_a_message_beside_known_failures_stays_the_same() {
    for (files, fixed, checks) in [(249, 12, 1), (250, 12, 1), (250, 1, 1), (15, 12, 500)] {
        let (told, all, read) = messages(files, fixed, checks);
        assert_eq!(told, all, "{files} files of {checks}");
        assert_eq!(read, fixed + (files - fixed) * checks);
        assert!(!told.contains("not read"), "{told}");
    }
}

/// Many files: their names were never shown beside what recovered.
#[test]
fn above_the_limit_of_files_the_message_stays_the_same_too() {
    for (files, fixed) in [(251, 12), (251, 1), (300, 2)] {
        let (told, all, read) = messages(files, fixed, 1);
        assert_eq!(told, all, "{files} files, {fixed} fixed");
        assert_eq!(read, fixed + 1);
    }
}

#[test]
fn above_the_limit_of_checks_a_message_counts_what_still_fails() {
    let (told, all, read) = messages(16, 12, 500);
    assert_eq!(read, 512);
    assert!(all.contains("still failing: 2000"), "{all}");
    let counted = "still failing: 2000\n      500 tests in [p] f00015.js\n      1500 checks in test files not read for this message";
    assert!(told.contains(counted), "{told}");
}
