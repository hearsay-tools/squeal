use super::{count, fixture::*, store, text};
use squeal_engine::outcomes::*;
use squeal_json::{array, object, parse, to_string};
use squeal_keys::failure::failure_text;

#[test]
fn module_skip_cannot_become_a_pass_on_restart() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let skip = object! {
        "end" => "completed", "durationMs" => 3, "failure" => None::<i64>,
        "completedFiles" => array![file().json()], "results" => array![], "fileErrors" => array![],
        "skippedFiles" => array![object!{"testFile" => file().json(), "reason" => "skip"}]
    };
    let b = batch(&mut db, "w", "A", "skip", Completion::Report(&skip));
    assert!(apply(&mut db, &b).is_empty());
    assert_eq!(text(&db, "SELECT outcome FROM results"), "skip");
    let before = history(&mut db, "w");
    assert_eq!(before[0].1.states[0].outcome, Outcome::Skip);
    let cancelled = batch(&mut db, "w", "A", "cancel", Completion::Cancelled(None));
    assert!(apply(&mut db, &cancelled).is_empty());
    assert_eq!(history(&mut db, "w"), before);
    assert_eq!(
        text(&db, "SELECT test_files FROM runs WHERE id='cancel'"),
        r#"[{"project":"p","path":"x.js"}]"#
    );
    let lost = batch(&mut db, "w", "A", "timeout", Completion::TimedOut(None));
    assert!(apply(&mut db, &lost).is_empty());
    assert_eq!(history(&mut db, "w")[0].1.key, None);
    assert_eq!(
        text(&db, "SELECT end_state FROM runs WHERE id='timeout'"),
        "timed-out"
    );
    assert_eq!(count(&db, "SELECT count(*) FROM results"), 1);
}

#[test]
fn exact_utf16_survives_lossy_text_and_repeat_is_quiet() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let report = parse(
        &to_string(&report(&[("case", "fail")]))
            .replace("oops", r"oops\ud800")
            .replace("case", r"case\ud800"),
    )
    .unwrap();
    for id in ["own", "again"] {
        let b = batch(&mut db, "w", "A", id, Completion::Report(&report));
        assert_eq!(apply(&mut db, &b).len(), usize::from(id == "own"));
        let s = &history(&mut db, "w")[0].1.states[0];
        assert!(!s.summary.as_ref().unwrap().is_well_formed());
        assert!(!s.fingerprint.as_ref().unwrap().is_well_formed());
        let expected = failure_text(
            s.summary.as_ref(),
            report["results"][0]["errors"].as_array().unwrap(),
        )
        .unwrap();
        assert_eq!(text(&db, "SELECT summary FROM failure_texts"), "oops�");
        assert_eq!(
            text(&db, "SELECT errors FROM failure_texts"),
            expected.errors
        );
        assert_eq!(text(&db, "SELECT id FROM failure_texts"), expected.id);
    }
}

#[test]
fn untrusted_even_when_check_count_still_matches() {
    for damage in [
        "UPDATE main.known_states SET outcome='pass' WHERE outcome='fail'",
        "UPDATE main.known_states SET origin_kind='inherited'",
        "UPDATE checks SET full_name='other' WHERE kind='test'",
        "DELETE FROM runs",
        "UPDATE runs SET test_files='[]'",
        "UPDATE meta SET value='broken' WHERE key LIKE 'dev.results.%'",
    ] {
        let mut db = store();
        inventory(&mut db, "w", Some("A"));
        run(&mut db, "w", "A", "local", &[("z", "fail")]);
        db.execute(damage, []).unwrap();
        assert!(history(&mut db, "w").is_empty(), "{damage}");
        inventory(&mut db, "w", Some("A"));
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM known_states WHERE validity='current'"
            ),
            0
        );
    }
}

#[test]
fn partial_cancel_stores_only_completed_files_and_keeps_selection_order() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    let report = report(&[("x", "pass")]);
    let copy = selected(
        &mut db,
        "w",
        "A",
        "partial",
        Completion::Cancelled(Some(&report)),
        &["z", "p"],
    );
    apply(&mut db, &copy);
    assert_eq!(
        text(&db, "SELECT test_files FROM runs"),
        // Only what the run stored has a set: the key, the test, then the file.
        r#"[{"project":"z","path":"x.js"},{"project":"p","path":"x.js","sets":["15261e93be3ff54d49ed70c6071694cc"]}]"#
    );
    // Pin the persisted witness independently of the recovery reader. The run's
    // row is part of it, so the set above too.
    assert_eq!(
        text(
            &db,
            "SELECT substr(value,1,64) FROM meta WHERE key LIKE 'dev.results.%'"
        ),
        "e0bd0e04690a9c5eedc1f6a6fe6b302090b3546b0275ee1bf45e45d509015d2c"
    );
    assert_eq!(text(&db, "SELECT DISTINCT project FROM checks"), "p");
    assert_eq!(count(&db, "SELECT count(*) FROM results"), 2);
    assert_eq!(history(&mut db, "w")[0].1.run.run_id, "partial");
}

#[test]
fn colliding_names_revoke_a_local_hit_without_overwriting_shared_history() {
    let mut db = store();
    inventory(&mut db, "w", Some("A"));
    run(&mut db, "w", "A", "old", &[("old", "pass")]);
    let collision = parse(
        &to_string(&report(&[("left", "fail"), ("right", "pass")]))
            .replace("left", r"a\ud800b")
            .replace("right", "a�b"),
    )
    .unwrap();
    let b = batch(
        &mut db,
        "w",
        "A",
        "ambiguous",
        Completion::Report(&collision),
    );
    assert!(apply(&mut db, &b).is_empty());
    inventory(&mut db, "w", Some("A"));
    assert_eq!(
        text(&db, "SELECT DISTINCT validity FROM known_states"),
        "unknown"
    );
    assert_eq!(history(&mut db, "w")[0].1.key, None);
    assert_eq!(text(&db, "SELECT DISTINCT run_id FROM results"), "old");
    assert_eq!(count(&db, "SELECT count(*) FROM checks"), 2);
}

/// A start leaves out what it cannot prove, so the engine takes the next result
/// as the first one. The store still knows what it was (032-962).
#[test]
fn a_step_after_a_lost_witness_is_from_the_stored_state() {
    use Kind::*;
    for (before, after, step) in [
        ("fail", "oops", None),
        ("fail", "other", Some((FailChanged, Outcome::Fail))),
        // No hook could have said that it passes.
        ("pass", "oops", Some((FirstSeenFail, Outcome::Unknown))),
        ("skip", "oops", Some((FirstSeenFail, Outcome::Skip))),
    ] {
        let mut db = store();
        inventory(&mut db, "w", Some("A"));
        run(&mut db, "w", "A", "before", &[("x", before)]);
        db.execute("DELETE FROM meta WHERE key LIKE 'dev.results.%'", [])
            .unwrap();
        assert!(history(&mut db, "w").is_empty());
        let failure = to_string(&report(&[("x", "fail"), ("new", "fail")])).replace("oops", after);
        let failure = parse(&failure).unwrap();
        let b = batch(&mut db, "w", "A", "after", Completion::Report(&failure));
        let steps: Vec<_> = (apply(&mut db, &b).into_iter())
            .map(|n| (n.transition.check, n.transition.kind, n.transition.from))
            .collect();
        let of = |name: &str| Check::Test(name.into());
        let known = step.map(|(kind, from)| (of("x"), kind, Some(from)));
        let new = Some((of("new"), FirstSeenFail, None));
        let expected: Vec<_> = known.into_iter().chain(new).collect();
        assert_eq!(steps, expected, "{before} {after}");
    }
}
