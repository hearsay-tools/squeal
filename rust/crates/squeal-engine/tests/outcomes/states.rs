use super::fixture::*;
use squeal_engine::outcomes::*;
use squeal_json::{Value, array, object, parse};
use squeal_keys::failure::failure_text;

fn kinds(out: &FileOutcome) -> Vec<Kind> {
    out.transitions.iter().map(|t| t.kind).collect()
}

#[test]
fn first_failure_changed_recovery_regression_then_unknown_without_a_result_key() {
    use Kind::*;
    let mut t = Tree::new("transitions");
    let first = t.run(1, &fail("bad /mine/one/file"));
    assert_eq!(kinds(&first), [FirstSeenFail]);
    assert_eq!(first.transitions[0].from, None);
    let repeat = t.run(2, &fail("bad /mine/two/file"));
    assert!(repeat.transitions.is_empty());
    let changed = t.run(3, &fail("different"));
    assert_eq!(kinds(&changed), [FailChanged]);
    assert_eq!(
        changed.transitions[0].from_fingerprint,
        first.states[0].fingerprint
    );
    assert_eq!(kinds(&t.run(4, &pass())), [FailToPass]);
    assert!(t.run(5, &pass()).transitions.is_empty());
    assert_eq!(kinds(&t.run(6, &fail("again"))), [PassToFail]);
    t.start(7);
    let lost = t.finish(7, Completion::Lost);
    assert_eq!(kinds(&lost.files[0]), [ToUnknown, ToUnknown]);
    assert_eq!(t.known().key, None);
    assert!(
        t.known()
            .states
            .iter()
            .all(|s| s.outcome == Outcome::Unknown && s.fingerprint.is_none())
    );
    assert!(t.run(8, &pass()).transitions.is_empty());
}

#[test]
fn ordered_errors_keep_utf16_units_and_use_node26_ansi_rules() {
    let mut t = Tree::new("utf16");
    let error = parse(r#"{"message":"\u001b[38:5:123m\ud800","name":"Error","location":{"path":"a","line":1,"column":2},"diff":null,"stack":"\ud801"}"#).unwrap();
    let result = with(
        fail("x")["results"][0].clone(),
        "errors",
        array![error.clone()],
    );
    let result = with(
        result,
        "location",
        object! {"path"=>"test.js", "line"=>9,"column"=>10},
    );
    let out = t.run(1, &with(pass(), "results", array![result]));
    let state = &out.states[0];
    assert_eq!(
        state.summary.as_ref(),
        parse(r#""\ud800""#).unwrap().as_js_str()
    );
    assert_eq!(
        state.fingerprint.as_ref(),
        parse(r#""Error: \ud800 @ a:1:2""#).unwrap().as_js_str()
    );
    assert_eq!(state.location.as_ref().unwrap().column, 2);
    assert_eq!(out.result_location(state).unwrap().column, 10);
    let text = &out.failures[&state.check].text;
    assert_eq!(
        **text,
        failure_text(state.summary.as_ref(), &[error]).unwrap()
    );
    assert!(text.errors.contains(r#"\ud801"#));
}

#[test]
fn restart_preserves_fingerprint_and_recognizes_old_unmasked_scratch() {
    let mut t = Tree::new("restart");
    t.run(1, &fail("bad /mine/one/file"));
    let mut known = t.known().clone();
    let old = "Error: bad /mine/one/file @ ?";
    known.states[0].fingerprint = Some(old.into());
    let mut restart = Tree::new("restore");
    restart.out.seed(&restart.ledger, &file(), known).unwrap();
    assert_eq!(restart.known().states[0].fingerprint.as_ref().unwrap(), old);
    assert!(
        restart
            .run(1, &fail("bad /mine/two/file"))
            .transitions
            .is_empty()
    );
}

#[test]
fn file_errors_expand_before_tests_but_preserve_a_real_result_afterward_and_retire_absent_checks() {
    let mut t = Tree::new("expand");
    t.run(1, &pass());
    let errors = fail("broken")["results"][0]["errors"].clone();
    let broken = with(
        pass(),
        "fileErrors",
        array![object! {"testFile"=>file().json(),"errors"=>errors}],
    );
    let load = t.run(2, &with(broken.clone(), "results", array![]));
    assert_eq!(kinds(&load), [Kind::PassToFail, Kind::PassToFail]);
    assert!(
        load.failures[&Check::File]
            .text
            .errors
            .contains(r#""phase":"load""#)
    );
    let after = t.run(3, &broken);
    assert_eq!(after.states[0].outcome, Outcome::Pass);
    assert!(
        after.failures[&Check::File]
            .text
            .errors
            .contains("after-tests")
    );
    let other = with(pass()["results"][0]["check"].clone(), "fullName", "renamed");
    let result = with(pass()["results"][0].clone(), "check", other);
    let fixed = t.run(4, &with(pass(), "results", array![result]));
    assert_eq!(kinds(&fixed), [Kind::FailToPass]);
    assert_eq!(fixed.retired, [Check::Test("works".into())]);
}

#[test]
fn module_skip_is_not_test_recovery() {
    let mut t = Tree::new("skip");
    t.run(1, &fail("bad"));
    let skipped = with(
        with(pass(), "results", array![]),
        "skippedFiles",
        array![object! {"testFile"=>file().json(),"reason"=>"todo"}],
    );
    let out = t.run(2, &skipped);
    assert!(out.transitions.is_empty());
    assert_eq!(out.states[0].outcome, Outcome::Skip);
    assert_eq!(out.states[1].check, Check::File);
    let result = with(pass()["results"][0].clone(), "outcome", "skip");
    let out = t.run(3, &with(pass(), "results", Value::Array(vec![result])));
    assert_eq!(out.states[0].outcome, Outcome::Skip);
}

#[test]
fn colliding_names_after_file_error_expansion_cannot_keep_a_same_key_hit() {
    let mut t = Tree::new("expanded-names");
    let named = |name| {
        let check = with(pass()["results"][0]["check"].clone(), "fullName", name);
        let result = with(pass()["results"][0].clone(), "check", check);
        with(pass(), "results", array![result])
    };
    let first = named(parse(r#""\ud800""#).unwrap());
    assert_eq!(t.run(1, &first).decision, Decision::Accepted);
    let after = with(
        named("�".into()),
        "fileErrors",
        array![
            object! {"testFile"=>file().json(),"errors"=>fail("broken")["results"][0]["errors"].clone()}
        ],
    );
    let out = t.run(2, &after);
    assert_eq!(out.decision, Decision::NameCollision);
    assert!(out.transitions.is_empty() && out.failures.is_empty() && out.retired.is_empty());
    assert_eq!(t.known().key, None);
    assert!(
        t.known()
            .states
            .iter()
            .all(|s| s.outcome == Outcome::Unknown)
    );
}

#[test]
fn a_seed_must_also_be_representable_when_reused_as_unknown() {
    let mut t = Tree::new("seed-names");
    t.run(1, &pass());
    let mut known = t.known().clone();
    known.states[0].check = Check::Test("�".into());
    let mut extra = known.states[0].clone();
    extra.check = Check::Test(squeal_json::JsString::from_utf16(vec![0xdc00]));
    known.states.push(extra);
    let mut restart = Tree::new("seed-alias");
    assert!(restart.out.seed(&restart.ledger, &file(), known).is_err());
}
